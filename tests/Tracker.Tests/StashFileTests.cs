using System.Runtime.CompilerServices;

public sealed class StashFileTests : IDisposable
{
    const string Orb = "Metadata/Items/Currency/CurrencyModValues";
    readonly string _folder = Path.Combine(Path.GetTempPath(), "tracker-tests-" + Guid.NewGuid().ToString("N"));

    public void Dispose() { if (Directory.Exists(_folder)) Directory.Delete(_folder, true); }

    static string Fixture([CallerFilePath] string here = "") => Path.Combine(Path.GetDirectoryName(here)!, "..", "..", "fixtures", "stash.json");

    static StashItem Normal(string id, string name) => new(id, name, null, "normal", true);

    static List<StashTab> Tabs()
    {
        var currency = new StashTab(7, "Currency", "CurrencyStash", null, "d2b428");
        currency.Add(Normal(Orb, "Divine Orb"), 5);
        currency.Add(Normal("Metadata/Items/Currency/CurrencyAddModToRare", "Exalted Orb"), 20);
        currency.Add(Normal(Orb, "Divine Orb"), 2);
        var loot = new StashTab(5, "Loot", "PremiumStash", "Sell", "c88c1e");
        loot.Add(new("Metadata/Items/Belts/Belt3", "Leather Belt", 3900067093, "unique", true), 1);
        loot.Add(Normal("Metadata/Items/Scarabs/ScarabAbyssNew1", "Abyss Scarab"), 3);
        loot.Add(Normal("Metadata/Items/MapFragments/Mortal1", "Mortal Grief"), 4);
        return [currency, loot, new StashTab(0, "1", "NormalStash", null, "7c5436")];
    }

    string Only() => Assert.Single(Directory.GetFiles(_folder));

    [Fact]
    public void Serializes_to_the_contract() =>
        Assert.Equal(File.ReadAllText(Fixture()).Trim(), StashFile.Json("Standard", "current", Tabs(), 1797469200000));

    [Fact]
    public void Is_written_again_only_when_something_changed_or_it_was_opened()
    {
        var file = new StashFile(_folder);
        Assert.True(file.Write("ash", "Standard", "current", Tabs(), 1, opened: true));
        Assert.False(file.Write("ash", "Standard", "current", Tabs(), 2, opened: false));
        Assert.Contains("\"t\":1,", File.ReadAllText(Only()));
        Assert.True(file.Write("ash", "Standard", "current", Tabs(), 3, opened: true));
        var tabs = Tabs();
        tabs[2].Add(Normal(Orb, "Divine Orb"), 1);
        Assert.True(file.Write("ash", "Standard", "current", tabs, 4, opened: false));
        Assert.Contains("\"t\":4,", File.ReadAllText(Only()));
    }

    [Fact]
    public void Each_account_and_league_has_its_own_file_without_the_name_in_it()
    {
        var file = new StashFile(_folder);
        file.Write("Ash", "Standard", "current", Tabs(), 1, opened: true);
        file.Write("Ash|Keepers", "Keepers", "current", Tabs(), 1, opened: true);
        Assert.Equal(2, Directory.GetFiles(_folder, "stash-*.json").Length);
        Assert.DoesNotContain(Directory.GetFiles(_folder), f => Path.GetFileName(f).Contains("ash|", StringComparison.OrdinalIgnoreCase));
        Assert.Equal(StashFile.Id("Ash"), StashFile.Id("ash"));
    }

    [Fact]
    public void A_failed_write_is_tried_again()
    {
        File.WriteAllText(_folder, "a file where the folder should be");
        var file = new StashFile(_folder);
        Assert.ThrowsAny<IOException>(() => file.Write("ash", "Standard", "current", Tabs(), 1, opened: false));
        File.Delete(_folder);
        Assert.True(file.Write("ash", "Standard", "current", Tabs(), 2, opened: false));
    }
}
