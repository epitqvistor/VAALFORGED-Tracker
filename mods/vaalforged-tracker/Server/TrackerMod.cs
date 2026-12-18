using System.Collections.Concurrent;
using System.Globalization;
using System.Runtime.CompilerServices;
using System.Security.Cryptography;
using System.Text;
using GameServer.Core.Protocol.Instance;
using GameServer.Core.Trade;
using GameServer.Modding;

/// <summary>
/// Vaalforged Tracker: writes map visits, what maps cost, picked-up items, kills, gold and what lies in an opened stash to data/mods/vaalforged-tracker/, for the program of the
/// same name. It only listens: no hook answers for the game, and a fault here never reaches it.
/// </summary>
public sealed class TrackerMod : IMod, IDisposable
{
    const long AliveEveryMs = 30_000, OpensWithinMs = 10_000;
    static readonly TimeSpan Beat = TimeSpan.FromSeconds(5), Look = TimeSpan.FromSeconds(2), Count = TimeSpan.FromSeconds(1);

    sealed class GroundOf(Player player) : IGround<WorldItemObject>
    {
        public bool WasTaken(uint id) => player.Instance.Ground.WasTaken(id);
        public IReadOnlyList<(uint Id, WorldItemObject Item)> All() => player.Instance.Ground.All();
    }

    /// <summary>What a player did to maps since their last messages were handled. Written down afterwards: other mods may still change the
    /// result of a craft, and a map device may still refuse.</summary>
    sealed class Bench
    {
        public readonly ConcurrentQueue<CurrencyCraftedContext> Crafts = new();
        public (MapOpening Request, long T)? Opening;
    }

    /// <summary>The clicked items of each player. Held weakly by player, so a disconnect releases them.</summary>
    readonly ConditionalWeakTable<Player, PickupLedger<WorldItemObject>> _ledgers = [];
    /// <summary>What lies on the ground of each player's area, to notice what another mod picks up for them.</summary>
    readonly ConditionalWeakTable<Player, GroundWatch<WorldItemObject>> _watches = [];
    readonly ConditionalWeakTable<Player, Bench> _benches = [];
    readonly Presence<Player> _presence = new(AliveEveryMs);
    readonly HashSet<Type> _faults = [];
    IModContext? _mod;
    EventLog? _events;
    Timer? _beat, _look, _count;
    StashFile? _stash;
    /// <summary>Players with their stash open, and whether it was read since they opened it.</summary>
    readonly ConcurrentDictionary<Player, bool> _looking = [];
    readonly Lock _reading = new();
    /// <summary>The kills and gold of each player in an area.</summary>
    readonly ConcurrentDictionary<Player, Tally> _tallies = [];

    public void Load(IModContext mod)
    {
        _mod = mod;
        string id = mod.Manifest.Id;
        string folder = Path.GetFullPath(Path.Combine("data", "mods", id));
        _events = new(folder, Say, () => DateTime.UtcNow);
        _stash = new(folder);

        GameEvents.PlayerEntered.Add(id, player => Safely(() => Entered(player)));
        GameEvents.PlayerLeaving.Add(id, (player, why) => Safely(() => Leaving(player, why)));
        GameEvents.MapCompleted.Add(id, player => Safely(() => Write(player, TrackerKind.Completed)));
        GameEvents.MessagesHandled.Add(id, (player, _) => Handled(player));
        GameEvents.GroundItemUse.Add(id, (player, itemId, ground, _, _) =>
        {
            Safely(() => Clicked(player, itemId, ground));
            return NotOurs;
        });
        // Another mod may pick items up for the player; the ground tells what it took.
        GameEvents.AreaTick.Add(id, GameEvents.Always((player, seconds) =>
            WatchOf(player).Due(seconds) ? Safely(() => Watch(player, leaving: false)) : Task.CompletedTask));
        // Each drop as it falls, so an item another mod takes at once still counts. It never holds the item for anyone.
        GameEvents.GroundItemAllocating.Add(id, (player, ground) =>
        {
            Safely(() => { if (Counts(ground)) WatchOf(player).Dropped(ground); });
            return null;
        });
        GameEvents.CurrencyCrafted.Add(id, craft => Safely(() => Crafted(craft)));
        GameEvents.MapOpening.Add(id, request => { if (!request.Campaign) _benches.GetOrCreateValue(request.Player).Opening = (request, Now); });
        // Minions', totems' and traps' kills are the player's, too. This runs inside the kill, so it only counts.
        GameEvents.Kill.Add(id, kill => { if (_tallies.TryGetValue(kill.Player, out var tally)) tally.Killed((int)kill.Monster.Rarity); });
        // A player who stands still sends nothing the mod would hear of, so the signs of life have a clock of their own.
        _beat = new(_ => Safely(() => _presence.Beat(Now, player => player.Closed, player => Write(player, TrackerKind.Alive))), null, Beat, Beat);
        // Reading a large stash takes a moment, so it is done here and not while the game waits for an answer.
        _look = new(_ => Safely(LookIntoStashes), null, Look, Look);
        _count = new(_ => Safely(CountUp), null, Count, Count);
        Say($"writing to data/mods/{id}/");
    }

    static readonly Task<bool> NotOurs = Task.FromResult(false);

    static string LeagueOf(Player player) => player.Character.League is { Length: > 0 } league ? league : ExchangeRates.Standard;

    // The open map's level, else the area's own.
    static int LevelOf(Player player) =>
        player.Instance?.Map is { Area.Level: > 0 } map && map.Area.Hash16 == player.Layout.Hash ? map.Area.Level : ServerLevels.AreaLevel(player.Layout.Id);

    static long Now => DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();

    PickupLedger<WorldItemObject> LedgerOf(Player player) => _ledgers.GetValue(player, _ => new(i => i.Item.StackSize, Remainder));

    GroundWatch<WorldItemObject> WatchOf(Player player) => _watches.GetValue(player, _ => new(i => i.Item.StackSize, Remainder));

    void Entered(Player player)
    {
        int level = LevelOf(player);
        _presence.Enter(player, Now, () => Write(player, TrackerKind.Enter, level: level));
        var tally = new Tally(GoldOf(player));
        _tallies[player] = tally;
        Tell(player, tally);
    }

    void Leaving(Player player, string why)
    {
        Watch(player, leaving: true);
        Settle(player, leaving: true);
        if (_tallies.TryRemove(player, out var tally)) Tell(player, tally, last: true);
        _presence.Leave(player, () => Write(player, TrackerKind.Leave, why: why));
    }

    void Clicked(Player player, uint id, WorldItemObject ground)
    {
        WatchOf(player).Clicked(id, ground);
        if (!Counts(ground)) return;
        LedgerOf(player).Clicked(id, ground, new GroundOf(player), Now);
    }

    /// <summary>Gold has a count of its own, and quest items and what a player dropped are not loot.</summary>
    static bool Counts(WorldItemObject ground) =>
        !ground.PlayerDropped && Program.Items.ByHash(ground.Item.TypeHash) is { Quest: null } type && type.Class != ItemDrops.GoldClass;

    /// <summary>Writes down what left the ground without the player's click.</summary>
    void Watch(Player player, bool leaving)
    {
        if (player.Closed || (player.LeavingArea && !leaving) || player.Instance is not { } area) return;
        var lying = area.Ground.All().Where(g => Counts(g.Item)).ToList();
        foreach (var (ground, count) in WatchOf(player).Look(lying, alone: area.Connections <= 1)) WritePickup(player, ground, count, taken: true);
    }

    // Runs after every read of client messages: nothing is allocated unless there is something to do.
    Task Handled(Player player)
    {
        if (LedgerOf(player).HasPending) Safely(() => Settle(player, leaving: false));
        if (_benches.TryGetValue(player, out var bench) && (bench.Opening is not null || !bench.Crafts.IsEmpty)) Safely(() => WorkedOn(player, bench));
        if (player.StashOpen && !_looking.ContainsKey(player)) _looking.TryAdd(player, false);
        // Messages also come while an area loads, before PlayerEntered, and after the player left it.
        if (player.Connection.PlayerSent && !player.LeavingArea && !player.Closed)
        {
            _presence.Seen(player, Now);
            // The mod was loaded while the player was already in the area.
            if (!_tallies.ContainsKey(player)) Safely(() => _tallies.TryAdd(player, new(GoldOf(player))));
        }
        return Task.CompletedTask;
    }

    void CountUp()
    {
        foreach (var (player, tally) in _tallies)
        {
            if (player.Closed) _tallies.TryRemove(player, out _);
            else if (!player.LeavingArea) Safely(() => Tell(player, tally));
        }
    }

    void Tell(Player player, Tally tally, bool last = false) =>
        tally.Tell(GoldOf(player), info => _events?.Write(Line(player, TrackerKind.Tally) with { Tally = info }), last);

    static long GoldOf(Player player) => Game.PersonalStashOf(player).Gold;

    void Crafted(CurrencyCraftedContext craft)
    {
        // A preview (Hinekora's Lock) spends nothing.
        if (!craft.Preview && craft.Currency is not null && IsMap(craft.Before)) _benches.GetOrCreateValue(craft.Player).Crafts.Enqueue(craft);
    }

    static bool IsMap(Item item) => Program.Items.ByHash(item.TypeHash) is { Class: MapDevice.MapClass or MapDevice.MapKeyClass };

    void WorkedOn(Player player, Bench bench)
    {
        while (bench.Crafts.TryDequeue(out var craft))
        {
            if (Program.Items.ByHash(craft.CurrencyTypeHash) is not { } currency) continue;
            _events?.Write(Line(player, TrackerKind.Craft) with
            {
                Craft = new(KeyOf(craft.Before), KeyOf(craft.Result), currency.Id, currency.Name, PricesFor(player)),
            });
        }
        if (bench.Opening is not var (request, since)) return;
        // The device took its items only if the map that stands open is the one that was asked for.
        bool opened = request.Opening is { } asked && MapDevice.OpenOf(Program.CharacterName(player)) is { } open
            && ReferenceEquals(open.Mods, asked.Mods) && open.Area == asked.Area;
        if (!opened)
        {
            if (request.Opening is null || Now - since > OpensWithinMs) bench.Opening = null;
            return;
        }
        bench.Opening = null;
        _events?.Write(Line(player, TrackerKind.Open) with { Open = OpenOf(request, request.Opening!, PricesFor(player)) });
    }

    static OpenInfo OpenOf(MapOpening request, MapDevice.Opening opening, string prices)
    {
        var slots = request.Slots;
        var taken = (request.ConsumeSlots ?? [.. Enumerable.Range(0, slots.Count)]).Select(i => slots[i]);
        var map = slots.FirstOrDefault(s => s.IsMap);
        var item = map.SourceItem;
        return new(opening.Area.Id, prices, opening.Mods.Quantity, opening.Mods.Rarity, opening.Mods.PackSize,
            item is null ? null : new(KeyOf(item), map.BaseId, map.Name, RarityOf(item), item.Quality, item.AlternateQualityType, item.Corrupted),
            item is null ? [] : ModsOf(item), SpentInfo.Counted(taken.Select(s => (s.BaseId, s.Name))));
    }

    /// <summary>The modifiers a player can read on the map.</summary>
    static IReadOnlyList<ModInfo> ModsOf(Item item) => !item.Identified ? [] :
    [
        .. from rolled in item.Mods
           let mod = Program.Items.Mods.ByHash(rolled.Hash)
           where mod is not null
           select new ModInfo(mod.Id, [.. mod.Stats.Zip(rolled.Values, (stat, value) => (stat.Name, value))]),
    ];

    /// <summary>Tells one map from another by what currency can change. Two maps alike in all of it share a key, and then they are worth the same.</summary>
    static string KeyOf(Item item)
    {
        var text = new StringBuilder();
        text.Append(CultureInfo.InvariantCulture, $"{item.TypeHash} {(int)item.Rarity} {item.ItemLevel} {item.Quality} {item.AlternateQualityType} {item.Corrupted} {item.Identified} {item.FracturedCount}");
        foreach (uint word in item.NameWords) text.Append(CultureInfo.InvariantCulture, $" w{word}");
        foreach (var mod in item.Mods) text.Append(CultureInfo.InvariantCulture, $" m{(int)mod.Section},{mod.Hash}:{string.Join(',', mod.Values)}");
        return Convert.ToHexStringLower(SHA256.HashData(Encoding.UTF8.GetBytes(text.ToString())).AsSpan(0, 8));
    }

    void Settle(Player player, bool leaving)
    {
        foreach (var (ground, count) in LedgerOf(player).Settle(new GroundOf(player), Now, leaving)) WritePickup(player, ground, count);
    }

    void WritePickup(Player player, WorldItemObject ground, int count, bool taken = false)
    {
        var item = ground.Item;
        if (Program.Items.ByHash(item.TypeHash) is not { } type) return;
        Write(player, TrackerKind.Pickup, pickup: new(type.Id, type.Name, WordOf(item), count, RarityOf(item), item.ItemLevel, item.Identified,
            PricesFor(player), IsFoulborn(item), taken));
    }

    /// <summary>Also before it is identified: the program needs the name to find the price.</summary>
    static uint? WordOf(Item item) => item is { Rarity: ItemRarity.Unique, NameWords: [var first, ..] } ? first : null;

    static bool IsFoulborn(Item item) => item.Rarity == ItemRarity.Unique
        && item.Mods.Any(m => Program.Items.Mods.ByHash(m.Hash)?.Id.StartsWith("MutatedUnique", StringComparison.Ordinal) == true);

    static string RarityOf(Item item) => item.Rarity.ToString().ToLowerInvariant();

    void LookIntoStashes()
    {
        if (!_reading.TryEnter()) return; // the last look still goes on
        try
        {
            foreach (var (player, seen) in _looking)
            {
                // Once more after it was closed: the last change may be younger than the last look.
                bool open = player.StashOpen && !player.Closed && !player.LeavingArea;
                if (!open) _looking.TryRemove(player, out _);
                Safely(() =>
                {
                    var key = AccountStash.Key(player.Character.Account ?? player.Character.Name ?? "", player.Character.League);
                    _stash?.Write(key, LeagueOf(player), PricesFor(player), TabsOf(Game.PersonalStashOf(player)), Now, opened: !seen);
                    if (open) _looking[player] = true;
                });
            }
        }
        finally { _reading.Exit(); }
    }

    /// <summary>The tabs in the order the player sees them. Only reads: each call below gives a copy.</summary>
    static List<StashTab> TabsOf(AccountStash stash)
    {
        var records = stash.Records(null);
        bool InFolder(InstanceStash.Tab r) => r.Parent < records.Count && records[r.Parent].Type == StashRules.Folder;
        var tabs = new Dictionary<int, StashTab>();
        foreach (var r in records
            .Where(r => !r.Hidden && r.HiddenKey == 0 && r.Type != StashRules.Folder)
            .OrderBy(r => InFolder(r) ? records[r.Parent].Position : r.Position).ThenBy(r => r.Position).ThenBy(r => r.Index))
        {
            tabs[r.Index] = new(r.Index, r.Name, stash.TypeOf(r.Index), InFolder(r) ? records[r.Parent].Name : null,
                string.Create(CultureInfo.InvariantCulture, $"{r.R:x2}{r.G:x2}{r.B:x2}"));
        }
        foreach (var r in records)
        {
            // A page of a map or unique tab belongs to that tab.
            if (!tabs.TryGetValue(r.HiddenKey == 0 ? r.Index : r.Parent, out var tab)) continue;
            foreach (var held in stash.Inventory(r.Index).Items)
            {
                if (Program.Items.ByHash(held.Item.TypeHash) is not { } type) continue;
                tab.Add(new(type.Id, type.Name, WordOf(held.Item), RarityOf(held.Item), held.Item.Identified, IsFoulborn(held.Item)), held.Item.StackSize);
            }
        }
        return [.. tabs.Values];
    }

    // As the Currency Exchange picks its table (CurrencyExchangeModule).
    static string PricesFor(Player player)
    {
        var options = ExchangeRateStore.Options;
        var table = LeagueOf(player) == ExchangeRates.Standard ? options.StandardPrices : options.LeaguePrices;
        return table == ExchangeRatesLeague.Standard ? "standard" : "current";
    }

    // What stayed of a stack that did not fit whole: the same item in the same cell with fewer in it.
    static int Remainder(WorldItemObject clicked, WorldItemObject other) =>
        other.GridX == clicked.GridX && other.GridY == clicked.GridY && other.Item.StackSize < clicked.Item.StackSize
        && other.Item == clicked.Item with { StackSize = other.Item.StackSize } ? other.Item.StackSize : 0;

    static TrackerEvent Line(Player player, TrackerKind kind, int? level = null, string? why = null, PickupInfo? pickup = null) =>
        new(kind, Now, player.Character.Name ?? "", LeagueOf(player), player.Layout.Id, player.Seed, level, why, pickup);

    void Write(Player player, TrackerKind kind, int? level = null, string? why = null, PickupInfo? pickup = null) =>
        _events?.Write(Line(player, kind, level, why, pickup));

    Task Safely(Action act)
    {
        try { act(); }
#pragma warning disable CA1031 // a tracker's fault must not reach the game
        catch (Exception ex)
#pragma warning restore CA1031
        {
            bool first;
            lock (_faults) first = _faults.Add(ex.GetType());
            if (first) Say(ex.ToString());
        }
        return Task.CompletedTask;
    }

    void Say(string text) => _mod?.Log($"[{_mod.Manifest.Id}] {text}");

    public void Dispose()
    {
        _beat?.Dispose();
        _look?.Dispose();
        _count?.Dispose();
        _tallies.Clear();
        _looking.Clear();
        _events?.Dispose();
    }
}
