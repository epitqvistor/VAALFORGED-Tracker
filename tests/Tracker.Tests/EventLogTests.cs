using System.Runtime.CompilerServices;

public sealed class EventLogTests : IDisposable
{
    readonly string _folder = Path.Combine(Path.GetTempPath(), "tracker-tests-" + Guid.NewGuid().ToString("N"));
    readonly List<string> _said = [];
    DateTime _now = new(2026, 12, 17, 23, 59, 0, DateTimeKind.Utc);

    public void Dispose() { if (Directory.Exists(_folder)) Directory.Delete(_folder, true); }

    static TrackerEvent At(TrackerKind kind, long t, int? level = null, string? why = null, PickupInfo? pickup = null) =>
        new(kind, t, "Ash", "Standard", "MapWorldsDunes", 7, level, why, pickup);

    static string Fixture([CallerFilePath] string here = "") =>
        Path.Combine(Path.GetDirectoryName(here)!, "..", "..", "fixtures", "events", "contract.jsonl");

    EventLog Open() => new(_folder, s => { lock (_said) _said.Add(s); }, () => _now);
    string[] Lines(string day) => File.ReadAllLines(Path.Combine(_folder, $"events-{day}.jsonl"));

    [Fact]
    public void Events_serialize_to_the_contract()
    {
        TrackerEvent[] events =
        [
            At(TrackerKind.Enter, 1797469200000, level: 83),
            At(TrackerKind.Pickup, 1797469260000, pickup: new("Metadata/Items/Currency/CurrencyModValues", "Divine Orb", null, 2, "normal", 1, true, "current")),
            At(TrackerKind.Completed, 1797469500000),
            At(TrackerKind.Alive, 1797469530000),
            At(TrackerKind.Leave, 1797469560000, why: "left the area"),
            new(TrackerKind.Craft, 1797469570000, "Ash", "Standard", "Hideout1", 1)
            {
                Craft = new("a1", "b2", "Metadata/Items/Currency/CurrencyRerollRare", "Chaos Orb", "current"),
            },
            new(TrackerKind.Open, 1797469580000, "Ash", "Standard", "Hideout1", 1)
            {
                Open = new("MapWorldsDunes", "current", 96, 45, 32,
                    new("b2", "Metadata/Items/Maps/MapKeyTier16", "Map (Tier 16)", "rare", 20, 12, true),
                    [new("MapMonsterLife3", [("map_monsters_life_+%", 40), ("map_item_drop_quantity_+%", 13)])],
                    SpentInfo.Counted(
                    [
                        ("Metadata/Items/Maps/MapKeyTier16", "Map (Tier 16)"),
                        ("Metadata/Items/Scarabs/ScarabMapsNew1", "Cartography Scarab"),
                        ("Metadata/Items/Scarabs/ScarabMapsNew1", "Cartography Scarab"),
                    ])),
            },
            At(TrackerKind.Tally, 1797469590000) with { Tally = new(41, 12, 3, 1, 1250) },
        ];
        Assert.Equal(File.ReadAllLines(Fixture()), events.Select(e => e.ToJson()));
    }

    [Fact]
    public void What_another_mod_took_is_marked()
    {
        var p = new PickupInfo("B", "N", null, 1, "normal", 1, true, "current");
        Assert.EndsWith(",\"prices\":\"current\",\"taken\":true}", At(TrackerKind.Pickup, 1, pickup: p with { Taken = true }).ToJson());
        Assert.DoesNotContain("taken", At(TrackerKind.Pickup, 1, pickup: p).ToJson());
    }

    [Fact]
    public void A_set_of_fragments_opens_an_area_without_a_map()
    {
        var open = new OpenInfo("MapWorldsShapersRealm", "standard", 0, 0, 0, null, [], SpentInfo.Counted([("F", "Fragment")]));
        string json = new TrackerEvent(TrackerKind.Open, 1, "Ash", "Standard", "Hideout1", 1) { Open = open }.ToJson();
        Assert.Contains("\"map\":null,\"mods\":[],\"spent\":[{\"base\":\"F\",\"name\":\"Fragment\",\"count\":1}]", json);
    }

    [Fact]
    public void Names_stay_readable_text()
    {
        string json = new TrackerEvent(TrackerKind.Enter, 1, "Zażółć", "Standard", "A", 1).ToJson();
        Assert.Contains("Zażółć", json);
        Assert.DoesNotContain('\n', json);
    }

    [Fact]
    public void Writes_to_the_utc_day_file()
    {
        using (var log = Open())
        {
            log.Write(At(TrackerKind.Alive, new DateTimeOffset(2026, 12, 17, 23, 59, 59, TimeSpan.Zero).ToUnixTimeMilliseconds()));
            log.Write(At(TrackerKind.Alive, new DateTimeOffset(2026, 12, 18, 0, 0, 1, TimeSpan.Zero).ToUnixTimeMilliseconds()));
        }
        Assert.Single(Lines("2026-12-17"));
        Assert.Single(Lines("2026-12-18"));
    }

    [Fact]
    public async Task File_can_be_read_while_open()
    {
        using var log = Open();
        long t = new DateTimeOffset(_now).ToUnixTimeMilliseconds();
        log.Write(At(TrackerKind.Alive, t));
        string path = Path.Combine(_folder, "events-2026-12-17.jsonl"), text = "";
        for (int i = 0; i < 100 && !text.EndsWith('\n'); i++)
        {
            await Task.Delay(20);
            if (!File.Exists(path)) continue;
            using var s = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            text = await new StreamReader(s).ReadToEndAsync();
        }
        Assert.EndsWith("}\n", text);
    }

    [Fact]
    public void Deletes_files_older_than_30_days()
    {
        Directory.CreateDirectory(_folder);
        foreach (string f in new[] { "events-2026-11-16.jsonl", "events-2026-11-18.jsonl", "notes.txt" }) File.WriteAllText(Path.Combine(_folder, f), "x");
        using (var log = Open()) log.Write(At(TrackerKind.Alive, new DateTimeOffset(_now).ToUnixTimeMilliseconds()));
        Assert.Equal(["events-2026-11-18.jsonl", "events-2026-12-17.jsonl", "notes.txt"], Directory.GetFiles(_folder).Select(Path.GetFileName).Order());
    }

    [Fact]
    public void Failed_write_is_logged_once_and_never_throws()
    {
        File.WriteAllText(_folder, "a file where the folder should be");
        try
        {
            using (var log = Open()) for (int i = 0; i < 3; i++) log.Write(At(TrackerKind.Alive, i));
            Assert.Single(_said);
        }
        finally { File.Delete(_folder); }
    }

    [Fact]
    public void Write_after_dispose_is_ignored()
    {
        var log = Open();
        log.Dispose();
        log.Write(At(TrackerKind.Alive, 1));
        Assert.Empty(_said);
    }
}
