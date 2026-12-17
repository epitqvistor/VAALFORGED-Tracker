using System.Runtime.CompilerServices;
using GameServer.Core.Protocol.Instance;
using GameServer.Core.Trade;
using GameServer.Modding;

/// <summary>
/// Vaalforged Tracker: writes map visits and picked-up items to data/mods/vaalforged-tracker/, for the program of the
/// same name. It only listens: no hook answers for the game, and a fault here never reaches it.
/// </summary>
public sealed class TrackerMod : IMod, IDisposable
{
    const long AliveEveryMs = 30_000;

    /// <summary>What is known of a connected player. Held weakly by player, so a disconnect releases it.</summary>
    sealed class Watched
    {
        public readonly PickupLedger<WorldItemObject> Ledger = new(i => i.Item.StackSize, Remainder);
        long _lastLine;
        public bool Quiet(long now) => now - Volatile.Read(ref _lastLine) >= AliveEveryMs;
        public void Wrote(long now) => Volatile.Write(ref _lastLine, now);
    }

    sealed class GroundOf(Player player) : IGround<WorldItemObject>
    {
        public bool WasTaken(uint id) => player.Instance.Ground.WasTaken(id);
        public IReadOnlyList<(uint Id, WorldItemObject Item)> All() => player.Instance.Ground.All();
    }

    readonly ConditionalWeakTable<Player, Watched> _players = [];
    readonly HashSet<Type> _faults = [];
    IModContext? _mod;
    EventLog? _events;

    public void Load(IModContext mod)
    {
        _mod = mod;
        string id = mod.Manifest.Id;
        _events = new(Path.GetFullPath(Path.Combine("data", "mods", id)), Say, () => DateTime.UtcNow);

        GameEvents.PlayerEntered.Add(id, player => Safely(() => Entered(player)));
        GameEvents.PlayerLeaving.Add(id, (player, why) => Safely(() => Leaving(player, why)));
        GameEvents.MapCompleted.Add(id, player => Safely(() => Write(player, TrackerKind.Completed)));
        GameEvents.MessagesHandled.Add(id, (player, _) => Handled(player));
        GameEvents.GroundItemUse.Add(id, (player, itemId, ground, _, _) =>
        {
            Safely(() => Clicked(player, itemId, ground));
            return NotOurs;
        });
        Say($"writing to data/mods/{id}/");
    }

    static readonly Task<bool> NotOurs = Task.FromResult(false);

    static string LeagueOf(Player player) => player.Character.League is { Length: > 0 } league ? league : ExchangeRates.Standard;

    // The open map's level, else the area's own.
    static int LevelOf(Player player) =>
        player.Instance?.Map is { Area.Level: > 0 } map && map.Area.Hash16 == player.Layout.Hash ? map.Area.Level : ServerLevels.AreaLevel(player.Layout.Id);

    static long Now => DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();

    Watched Of(Player player) => _players.GetValue(player, _ => new());

    void Entered(Player player) => Write(player, TrackerKind.Enter, level: LevelOf(player));

    void Leaving(Player player, string why)
    {
        Settle(player, leaving: true);
        Write(player, TrackerKind.Leave, why: why);
    }

    void Clicked(Player player, uint id, WorldItemObject ground)
    {
        if (ground.PlayerDropped || Program.Items.ByHash(ground.Item.TypeHash) is not { Quest: null } type || type.Class == ItemDrops.GoldClass) return;
        Of(player).Ledger.Clicked(id, ground, new GroundOf(player), Now);
    }

    // Runs after every read of client messages: nothing is allocated unless there is something to do.
    Task Handled(Player player)
    {
        var watched = Of(player);
        if (watched.Ledger.HasPending) Safely(() => Settle(player, leaving: false));
        if (watched.Quiet(Now)) Safely(() => Write(player, TrackerKind.Alive));
        return Task.CompletedTask;
    }

    void Settle(Player player, bool leaving)
    {
        foreach (var (ground, count) in Of(player).Ledger.Settle(new GroundOf(player), Now, leaving))
        {
            var item = ground.Item;
            if (Program.Items.ByHash(item.TypeHash) is not { } type) continue;
            uint? word = item is { Rarity: ItemRarity.Unique, Identified: true, NameWords: [var first, ..] } ? first : null;
            Write(player, TrackerKind.Pickup, pickup: new(type.Id, type.Name, word, count, item.Rarity.ToString().ToLowerInvariant(),
                item.ItemLevel, item.Identified, PricesFor(player)));
        }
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
        long now = Now;
        Of(player).Wrote(now);
        _events?.Write(new(kind, now, player.Character.Name ?? "", LeagueOf(player), player.Layout.Id, player.Seed, level, why, pickup));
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

    public void Dispose() => _events?.Dispose();
}
