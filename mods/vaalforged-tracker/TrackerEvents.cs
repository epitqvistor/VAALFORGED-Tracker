using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;

public enum TrackerKind { Enter, Leave, Pickup, Completed, Alive, Craft, Open, Tally }

/// <param name="Word">A unique's name: the HASH32 of its row in the client's Words table.</param>
/// <param name="Prices">"standard" or "current": the table this server's Currency Exchange trades the character's league by.</param>
/// <param name="Foulborn">The unique has Foulborn modifiers, which give it another worth.</param>
/// <param name="Taken">Another mod picked it up for the player: it left the ground without the player's click.</param>
public sealed record PickupInfo(string Base, string Name, uint? Word, int Count, string Rarity, int ItemLevel, bool Identified, string Prices,
    bool Foulborn = false, bool Taken = false);

/// <summary>A currency item used on a map. <paramref name="From"/> and <paramref name="To"/> tell which map it was before and after, so that
/// the program can add up what was spent on one map until it is opened.</summary>
public sealed record CraftInfo(string From, string To, string Base, string Name, string Prices);

/// <param name="QualityType">The client's AlternateQualityTypes row, when a chisel gave another kind of quality.</param>
public sealed record MapInfo(string Key, string Base, string Name, string Rarity, int Quality, int? QualityType, bool Corrupted);

public sealed record ModInfo(string Id, IReadOnlyList<(string Stat, int Value)> Stats);

public sealed record SpentInfo(string Base, string Name, int Count)
{
    /// <summary>One entry per kind of item, in the order they were met.</summary>
    public static IReadOnlyList<SpentInfo> Counted(IEnumerable<(string Base, string Name)> items) =>
        [.. items.GroupBy(i => i).Select(g => new SpentInfo(g.Key.Base, g.Key.Name, g.Count()))];
}

/// <summary>A map device that opened an area, with everything it took.</summary>
/// <param name="Opens">The WorldAreas Id of the area.</param>
/// <param name="Map">Null when fragments alone opened it.</param>
public sealed record OpenInfo(string Opens, string Prices, int Quantity, int ItemRarity, int PackSize, MapInfo? Map,
    IReadOnlyList<ModInfo> Mods, IReadOnlyList<SpentInfo> Spent);

/// <summary>One line of the event file, which the Vaalforged Tracker program reads. T is UTC milliseconds.</summary>
public sealed record TrackerEvent(TrackerKind Kind, long T, string Character, string League, string Area, uint Seed,
    int? Level = null, string? Why = null, PickupInfo? Pickup = null)
{
    public CraftInfo? Craft { get; init; }
    public OpenInfo? Open { get; init; }
    public TallyInfo? Tally { get; init; }

    public string ToJson()
    {
        using var buffer = new MemoryStream();
        using (var w = new Utf8JsonWriter(buffer, new JsonWriterOptions { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping }))
        {
            w.WriteStartObject();
            w.WriteNumber("v", 1);
            w.WriteString("e", Kind switch
            {
                TrackerKind.Enter => "enter",
                TrackerKind.Leave => "leave",
                TrackerKind.Pickup => "pickup",
                TrackerKind.Completed => "completed",
                TrackerKind.Craft => "craft",
                TrackerKind.Open => "open",
                TrackerKind.Tally => "tally",
                _ => "alive",
            });
            w.WriteNumber("t", T);
            w.WriteString("character", Character);
            w.WriteString("league", League);
            w.WriteString("area", Area);
            w.WriteNumber("seed", Seed);
            if (Level is { } level) w.WriteNumber("level", level);
            if (Why is not null) w.WriteString("why", Why);
            if (Pickup is { } p)
            {
                w.WriteString("base", p.Base);
                w.WriteString("name", p.Name);
                if (p.Word is { } word) w.WriteNumber("word", word); else w.WriteNull("word");
                w.WriteNumber("count", p.Count);
                w.WriteString("rarity", p.Rarity);
                w.WriteNumber("itemLevel", p.ItemLevel);
                w.WriteBoolean("identified", p.Identified);
                w.WriteString("prices", p.Prices);
                if (p.Foulborn) w.WriteBoolean("foulborn", true);
                if (p.Taken) w.WriteBoolean("taken", true);
            }
            if (Craft is { } c)
            {
                w.WriteString("from", c.From);
                w.WriteString("to", c.To);
                w.WriteString("base", c.Base);
                w.WriteString("name", c.Name);
                w.WriteString("prices", c.Prices);
            }
            if (Open is { } o) WriteOpen(w, o);
            if (Tally is { } tally)
            {
                w.WriteStartArray("kills");
                foreach (int n in (ReadOnlySpan<int>)[tally.Normal, tally.Magic, tally.Rare, tally.Unique]) w.WriteNumberValue(n);
                w.WriteEndArray();
                w.WriteNumber("gold", tally.Gold);
            }
            w.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.ToArray());
    }

    static void WriteOpen(Utf8JsonWriter w, OpenInfo o)
    {
        w.WriteString("opens", o.Opens);
        w.WriteString("prices", o.Prices);
        w.WriteNumber("quantity", o.Quantity);
        w.WriteNumber("itemRarity", o.ItemRarity);
        w.WriteNumber("packSize", o.PackSize);
        if (o.Map is { } m)
        {
            w.WriteStartObject("map");
            w.WriteString("key", m.Key);
            w.WriteString("base", m.Base);
            w.WriteString("name", m.Name);
            w.WriteString("rarity", m.Rarity);
            w.WriteNumber("quality", m.Quality);
            if (m.QualityType is { } type) w.WriteNumber("qualityType", type); else w.WriteNull("qualityType");
            w.WriteBoolean("corrupted", m.Corrupted);
            w.WriteEndObject();
        }
        else w.WriteNull("map");
        w.WriteStartArray("mods");
        foreach (var mod in o.Mods)
        {
            w.WriteStartObject();
            w.WriteString("id", mod.Id);
            w.WriteStartArray("stats");
            foreach (var (stat, value) in mod.Stats)
            {
                w.WriteStartArray();
                w.WriteStringValue(stat);
                w.WriteNumberValue(value);
                w.WriteEndArray();
            }
            w.WriteEndArray();
            w.WriteEndObject();
        }
        w.WriteEndArray();
        w.WriteStartArray("spent");
        foreach (var s in o.Spent)
        {
            w.WriteStartObject();
            w.WriteString("base", s.Base);
            w.WriteString("name", s.Name);
            w.WriteNumber("count", s.Count);
            w.WriteEndObject();
        }
        w.WriteEndArray();
    }
}
