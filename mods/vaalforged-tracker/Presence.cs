/// <summary>
/// Who is in an area, and when a sign of life is due for them. Lines about coming, going and being here are written under
/// one lock, so none of them can land after its player left.
/// </summary>
public sealed class Presence<TPlayer>(long everyMs) where TPlayer : class
{
    readonly Lock _gate = new();
    readonly Dictionary<TPlayer, long> _lastSign = [];

    public void Enter(TPlayer player, long now, Action write)
    {
        lock (_gate)
        {
            _lastSign[player] = now;
            write();
        }
    }

    /// <summary>A player who plays but was not seen entering: the mod was loaded meanwhile.</summary>
    public void Seen(TPlayer player, long now)
    {
        lock (_gate) _lastSign.TryAdd(player, now);
    }

    /// <summary>LocalExile can tell of one departure twice: for the area change, then for its closed connection.</summary>
    public void Leave(TPlayer player, Action write)
    {
        lock (_gate)
        {
            if (_lastSign.Remove(player)) write();
        }
    }

    public void Beat(long now, Func<TPlayer, bool> gone, Action<TPlayer> write)
    {
        lock (_gate)
        {
            foreach (var (player, last) in _lastSign.ToArray())
            {
                if (gone(player)) _lastSign.Remove(player);
                else if (now - last >= everyMs)
                {
                    _lastSign[player] = now;
                    write(player);
                }
            }
        }
    }
}
