using System.Collections.Concurrent;
using System.Globalization;
using System.Runtime.CompilerServices;
using GameServer.Core.Protocol.Instance;
using GameServer.Core.Trade;
using GameServer.Modding;

/// <summary>
/// Vaalforged Tracker: writes map visits, picked-up items and what lies in an opened stash to data/mods/vaalforged-tracker/, for the program of the
/// same name. It only listens: no hook answers for the game, and a fault here never reaches it.
/// </summary>
public sealed class TrackerMod : IMod, IDisposable
{
    const long AliveEveryMs = 30_000;
    static readonly TimeSpan Beat = TimeSpan.FromSeconds(5), Look = TimeSpan.FromSeconds(2);

    sealed class GroundOf(Player player) : IGround<WorldItemObject>
    {
        public bool WasTaken(uint id) => player.Instance.Ground.WasTaken(id);
        public IReadOnlyList<(uint Id, WorldItemObject Item)> All() => player.Instance.Ground.All();
    }

    /// <summary>The clicked items of each player. Held weakly by player, so a disconnect releases them.</summary>
    readonly ConditionalWeakTable<Player, PickupLedger<WorldItemObject>> _ledgers = [];
    readonly Presence<Player> _presence = new(AliveEveryMs);
    readonly HashSet<Type> _faults = [];
    IModContext? _mod;
    EventLog? _events;
    Timer? _beat, _look;
    StashFile? _stash;
    /// <summary>Players with their stash open, and whether it was read since they opened it.</summary>
    readonly ConcurrentDictionary<Player, bool> _looking = [];
    readonly Lock _reading = new();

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
        // A player who stands still sends nothing the mod would hear of, so the signs of life have a clock of their own.
        _beat = new(_ => Safely(() => _presence.Beat(Now, player => player.Closed, player => Write(player, TrackerKind.Alive))), null, Beat, Beat);
        // Reading a large stash takes a moment, so it is done here and not while the game waits for an answer.
        _look = new(_ => Safely(LookIntoStashes), null, Look, Look);
        Say($"writing to data/mods/{id}/");
    }

    static readonly Task<bool> NotOurs = Task.FromResult(false);

    static string LeagueOf(Player player) => player.Character.League is { Length: > 0 } league ? league : ExchangeRates.Standard;

    // The open map's level, else the area's own.
    static int LevelOf(Player player) =>
        player.Instance?.Map is { Area.Level: > 0 } map && map.Area.Hash16 == player.Layout.Hash ? map.Area.Level : ServerLevels.AreaLevel(player.Layout.Id);

    static long Now => DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();

    PickupLedger<WorldItemObject> LedgerOf(Player player) => _ledgers.GetValue(player, _ => new(i => i.Item.StackSize, Remainder));

    void Entered(Player player)
    {
        int level = LevelOf(player);
        _presence.Enter(player, Now, () => Write(player, TrackerKind.Enter, level: level));
    }

    void Leaving(Player player, string why)
    {
        Settle(player, leaving: true);
        _presence.Leave(player, () => Write(player, TrackerKind.Leave, why: why));
    }

    void Clicked(Player player, uint id, WorldItemObject ground)
    {
        if (ground.PlayerDropped || Program.Items.ByHash(ground.Item.TypeHash) is not { Quest: null } type || type.Class == ItemDrops.GoldClass) return;
        LedgerOf(player).Clicked(id, ground, new GroundOf(player), Now);
    }

    // Runs after every read of client messages: nothing is allocated unless there is something to do.
    Task Handled(Player player)
    {
        if (LedgerOf(player).HasPending) Safely(() => Settle(player, leaving: false));
        if (player.StashOpen && !_looking.ContainsKey(player)) _looking.TryAdd(player, false);
        // Messages also come while an area loads, before PlayerEntered, and after the player left it.
        if (player.Connection.PlayerSent && !player.LeavingArea && !player.Closed) _presence.Seen(player, Now);
        return Task.CompletedTask;
    }

    void Settle(Player player, bool leaving)
    {
        foreach (var (ground, count) in LedgerOf(player).Settle(new GroundOf(player), Now, leaving))
        {
            var item = ground.Item;
            if (Program.Items.ByHash(item.TypeHash) is not { } type) continue;
            Write(player, TrackerKind.Pickup, pickup: new(type.Id, type.Name, WordOf(item), count, RarityOf(item), item.ItemLevel, item.Identified,
                PricesFor(player)));
        }
    }

    static uint? WordOf(Item item) => item is { Rarity: ItemRarity.Unique, Identified: true, NameWords: [var first, ..] } ? first : null;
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
                tab.Add(new(type.Id, type.Name, WordOf(held.Item), RarityOf(held.Item), held.Item.Identified), held.Item.StackSize);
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

    void Write(Player player, TrackerKind kind, int? level = null, string? why = null, PickupInfo? pickup = null)
    {
        _events?.Write(new(kind, Now, player.Character.Name ?? "", LeagueOf(player), player.Layout.Id, player.Seed, level, why, pickup));
    }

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
        _looking.Clear();
        _events?.Dispose();
    }
}
