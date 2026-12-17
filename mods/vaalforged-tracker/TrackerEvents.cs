using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;

public enum TrackerKind { Enter, Leave, Pickup, Completed, Alive }

/// <param name="Word">A unique's name: the HASH32 of its row in the client's Words table.</param>
/// <param name="Prices">"standard" or "current": the table this server's Currency Exchange trades the character's league by.</param>
public sealed record PickupInfo(string Base, string Name, uint? Word, int Count, string Rarity, int ItemLevel, bool Identified, string Prices);

/// <summary>One line of the event file, which the Vaalforged Tracker program reads. T is UTC milliseconds.</summary>
public sealed record TrackerEvent(TrackerKind Kind, long T, string Character, string League, string Area, uint Seed,
    int? Level = null, string? Why = null, PickupInfo? Pickup = null)
{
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
            }
            w.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.ToArray());
    }
}
