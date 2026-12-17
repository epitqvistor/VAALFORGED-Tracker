using System.Globalization;
using System.Text.Encodings.Web;
using System.Text.Json;

/// <summary>One kind of item in a tab, all of its stacks together.</summary>
/// <param name="Word">As in <see cref="PickupInfo"/>.</param>
/// <param name="Foulborn">As in <see cref="PickupInfo"/>.</param>
public sealed record StashItem(string Base, string Name, uint? Word, string Rarity, bool Identified, bool Foulborn = false);

/// <summary>A tab as the player sees it: the pages of a map or unique tab are part of it.</summary>
/// <param name="Type">The stash type's name, such as "CurrencyStash".</param>
/// <param name="Colour">RRGGBB.</param>
public sealed record StashTab(int Index, string Name, string Type, string? Folder, string Colour)
{
    readonly Dictionary<StashItem, long> _items = [];

    public void Add(StashItem item, int count) => _items[item] = _items.GetValueOrDefault(item) + count;

    /// <summary>In an order of their own, so the same items give the same text wherever they lie.</summary>
    public IEnumerable<(StashItem Item, long Count)> Items() =>
        _items.OrderBy(p => p.Key.Base, StringComparer.Ordinal).ThenBy(p => p.Key.Word).ThenBy(p => p.Key.Foulborn).ThenBy(p => p.Key.Rarity, StringComparer.Ordinal)
            .ThenBy(p => p.Key.Identified).ThenBy(p => p.Key.Name, StringComparer.Ordinal).Select(p => (p.Key, p.Value));
}

/// <summary>
/// The last look into each stash, one file per account and league: stash-&lt;id&gt;.json. It is replaced as a whole, so the
/// program never reads half of one.
/// </summary>
public sealed class StashFile(string folder)
{
    readonly Dictionary<string, string> _written = [];

    /// <summary>Writes what is in the stash, unless it is what the file says already. <paramref name="opened"/>: the player
    /// has just opened it, so the time is news as well.</summary>
    public bool Write(string key, string league, string prices, IReadOnlyList<StashTab> tabs, long t, bool opened)
    {
        string content = Json(league, prices, tabs, 0);
        if (!opened && _written.GetValueOrDefault(key) == content) return false;
        Directory.CreateDirectory(folder);
        string path = Path.Combine(folder, $"stash-{Id(key)}.json"), draft = path + ".tmp";
        File.WriteAllText(draft, Json(league, prices, tabs, t));
        File.Move(draft, path, overwrite: true);
        _written[key] = content;
        return true;
    }

    /// <summary>Names an account's stash without its name (FNV-1a).</summary>
    public static string Id(string key)
    {
        uint hash = 2166136261;
        foreach (char c in key.ToUpperInvariant()) hash = unchecked((hash ^ c) * 16777619);
        return hash.ToString("x8", CultureInfo.InvariantCulture);
    }

    public static string Json(string league, string prices, IReadOnlyList<StashTab> tabs, long t)
    {
        using var buffer = new MemoryStream();
        using (var w = new Utf8JsonWriter(buffer, new JsonWriterOptions { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping }))
        {
            w.WriteStartObject();
            w.WriteNumber("v", 1);
            w.WriteNumber("t", t);
            w.WriteString("league", league);
            w.WriteString("prices", prices);
            w.WriteStartArray("tabs");
            foreach (var tab in tabs)
            {
                w.WriteStartObject();
                w.WriteNumber("index", tab.Index);
                w.WriteString("name", tab.Name);
                w.WriteString("type", tab.Type);
                w.WriteString("folder", tab.Folder);
                w.WriteString("colour", tab.Colour);
                w.WriteStartArray("items");
                foreach (var (item, count) in tab.Items())
                {
                    w.WriteStartObject();
                    w.WriteString("base", item.Base);
                    w.WriteString("name", item.Name);
                    if (item.Word is { } word) w.WriteNumber("word", word); else w.WriteNull("word");
                    w.WriteNumber("count", count);
                    w.WriteString("rarity", item.Rarity);
                    w.WriteBoolean("identified", item.Identified);
                    if (item.Foulborn) w.WriteBoolean("foulborn", true);
                    w.WriteEndObject();
                }
                w.WriteEndArray();
                w.WriteEndObject();
            }
            w.WriteEndArray();
            w.WriteEndObject();
        }
        return System.Text.Encoding.UTF8.GetString(buffer.ToArray());
    }
}
