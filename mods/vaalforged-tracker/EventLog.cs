using System.Globalization;
using System.Text;
using System.Threading.Channels;

/// <summary>Writes events to one file per UTC day, off the game's threads. A program may read the file meanwhile.</summary>
public sealed class EventLog : IDisposable
{
    const int KeepDays = 30;

    readonly string _folder;
    readonly Action<string> _log;
    readonly Func<DateTime> _utcNow;
    readonly Channel<TrackerEvent> _queue = Channel.CreateUnbounded<TrackerEvent>(new() { SingleReader = true });
    readonly Task _writer;
    bool _complained;

    public EventLog(string folder, Action<string> log, Func<DateTime> utcNow)
    {
        (_folder, _log, _utcNow) = (folder, log, utcNow);
        _writer = Task.Run(WriteAll);
    }

    public void Write(TrackerEvent e) => _queue.Writer.TryWrite(e);

    async Task WriteAll()
    {
        string? day = null;
        FileStream? file = null;
        try
        {
            while (await _queue.Reader.WaitToReadAsync().ConfigureAwait(false))
            {
                while (_queue.Reader.TryRead(out var e))
                {
                    try
                    {
                        string today = DateTimeOffset.FromUnixTimeMilliseconds(e.T).UtcDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
                        if (file is null || day != today)
                        {
                            file?.Dispose();
                            file = null;
                            Directory.CreateDirectory(_folder);
                            DeleteOld();
                            file = new(Path.Combine(_folder, $"events-{today}.jsonl"), FileMode.Append, FileAccess.Write, FileShare.ReadWrite | FileShare.Delete);
                            day = today;
                        }
                        file.Write(Encoding.UTF8.GetBytes(e.ToJson() + "\n"));
                    }
                    catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException) { Complain(ex); }
                }
                try { file?.Flush(); }
                catch (IOException ex) { Complain(ex); }
            }
        }
        finally { file?.Dispose(); }
    }

    void DeleteOld()
    {
        DateTime oldest = _utcNow().Date.AddDays(-KeepDays);
        foreach (string path in Directory.GetFiles(_folder, "events-*.jsonl"))
        {
            if (!DateTime.TryParseExact(Path.GetFileNameWithoutExtension(path)["events-".Length..], "yyyy-MM-dd", CultureInfo.InvariantCulture,
                    DateTimeStyles.None, out var day) || day >= oldest) continue;
            try { File.Delete(path); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { Complain(ex); }
        }
    }

    void Complain(Exception ex)
    {
        if (_complained) return;
        _complained = true;
        _log($"cannot write events: {ex.Message}");
    }

    public void Dispose()
    {
        _queue.Writer.TryComplete();
        try { _writer.Wait(TimeSpan.FromSeconds(2)); }
        catch (AggregateException ex) { Complain(ex.InnerException ?? ex); }
    }
}
