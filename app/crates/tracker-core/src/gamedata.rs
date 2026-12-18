//! Names and pictures from LocalExile's `client.db`, opened read only and read once.

use crate::events::Rarity;
use crate::rules::{AreaKind, Areas};
use crate::texts::StatTexts;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
#[error("cannot read client.db: {0}")]
pub struct DataError(#[from] rusqlite::Error);

/// The order is the one the windows list them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Currency,
    Scarab,
    Card,
    Map,
    /// Fragments, and the other things that open a map or an encounter: breachstones, logbooks, memories, keys.
    Fragment,
    Unique,
    Rare,
    Other,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Currency,
        Category::Scarab,
        Category::Card,
        Category::Map,
        Category::Fragment,
        Category::Unique,
        Category::Rare,
        Category::Other,
    ];
}

/// What the player chose to leave out of the loot, its value and the history: whole kinds, and single items.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Hidden {
    pub categories: Vec<Category>,
    pub items: Vec<HiddenItem>,
}

/// One kind of item, as the loot lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenItem {
    pub base: String,
    pub name: String,
}

impl Hidden {
    pub fn hides(&self, category: Category, base: &str, name: &str) -> bool {
        self.categories.contains(&category) || self.items.iter().any(|i| i.base == base && i.name == name)
    }
}

struct Area {
    name: String,
    kind: AreaKind,
    rune: Option<String>,
}

pub struct GameData {
    areas: HashMap<String, Area>,
    icons: HashMap<String, String>,
    /// The pictures of each unique by its name; a few look different on each base type.
    uniques: HashMap<String, Vec<String>>,
    /// For bases that have a colour, the words it goes by in the pictures of uniques.
    colours: HashMap<String, &'static [&'static str]>,
    words: HashMap<u32, String>,
    /// The item class of a base type.
    classes: HashMap<String, String>,
    /// What the Currency Exchange lists.
    traded: HashSet<String>,
    /// The kinds of quality a chisel gives, by their row: "Pack Size".
    qualities: HashMap<i64, String>,
    texts: StatTexts,
    hidden: Hidden,
    counts_taken: bool,
}

impl GameData {
    pub fn open(client_db: &Path) -> Result<GameData, DataError> {
        let db = open_untouched(client_db)?;
        let mut areas: HashMap<String, Area> = HashMap::new();
        let mut rows = db.prepare(
            "select w.Id, w.Name, w.IsTown or w.IsHideout, w.IsMapArea, nullif(a.Node_DDSFile, '')
             from WorldAreas w left join AtlasNode a on a.Area1 = w._row",
        )?;
        let mut rows = rows.query([])?;
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let kind = if flag(r, 2)? {
                AreaKind::Haven
            } else if flag(r, 3)? && !id.starts_with("Delve_") && !id.starts_with("Incursion_") {
                AreaKind::Map
            } else {
                AreaKind::Other
            };
            let name = r.get::<_, Option<String>>(1)?.unwrap_or_default();
            areas.entry(id).or_insert(Area { name, kind, rune: r.get(4)? });
        }
        let icons = pairs(
            &db,
            &format!(
                "select b.Id, {PICTURE} from BaseItemTypes b join ItemVisualIdentity v on v._row = b.ItemVisualIdentity where v.DDSFile <> ''"
            ),
        )?;
        let mut uniques: HashMap<String, Vec<String>> = HashMap::new();
        let mut looks = db.prepare(&format!(
            "select w.Text, {PICTURE} from UniqueStashLayout u join Words w on w._row = u.WordsKey
             join ItemVisualIdentity v on v._row = u.ItemVisualIdentityKey
             where v.DDSFile <> '' and not ifnull(u.IsAlternateArt, 0) order by u._row"
        ))?;
        for look in looks.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (name, picture) = look?;
            uniques.entry(name).or_default().push(picture);
        }
        let colours = pairs(&db, "select Id, Name from BaseItemTypes where Name <> ''")?;
        let colours = colours.into_iter().filter_map(|(id, name)| Some((id, colour(&name)?))).collect();
        let words = pairs(&db, "select HASH32, Text from Words where Text <> ''")?;
        let classes = pairs(&db, "select b.Id, c.Id from BaseItemTypes b join ItemClasses c on c._row = b.ItemClassesKey")?;
        let traded = db
            .prepare("select b.Id from CurrencyExchange e join BaseItemTypes b on b._row = e.Item")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        // Only words for a map's modifiers: without them there is still a history.
        let qualities = pairs(&db, "select _row, Description from AlternateQualityTypes").unwrap_or_default();
        let blocks = db.prepare("select block from stat_descriptions order by _row").and_then(|mut q| {
            let rows = q.query_map([], |r| r.get::<_, Option<String>>(0))?;
            rows.collect::<Result<Vec<_>, _>>()
        });
        let texts = StatTexts::read(blocks.unwrap_or_default().into_iter().flatten());
        Ok(GameData {
            areas,
            icons,
            uniques,
            colours,
            words,
            classes,
            traded,
            qualities,
            texts,
            hidden: Hidden::default(),
            counts_taken: false,
        })
    }

    pub fn area_name(&self, area: &str) -> Option<&str> {
        self.areas.get(area).map(|a| a.name.as_str()).filter(|n| !n.is_empty())
    }

    /// The Atlas picture of a map.
    pub fn rune(&self, area: &str) -> Option<&str> {
        self.areas.get(area)?.rune.as_deref()
    }

    /// An item's picture: a unique has its own, everything else that of its base type.
    pub fn icon(&self, base: &str, name: &str, rarity: Rarity) -> Option<&str> {
        let own = || {
            let looks = self.uniques.get(name).or_else(|| self.uniques.get(name.strip_prefix("Foulborn ")?))?;
            let file = |look: &str| look.rsplit('/').next().unwrap_or(look).to_lowercase();
            let of_base = self.colours.get(base).into_iter().copied().flatten();
            of_base.filter_map(|c| looks.iter().find(|l| file(l).contains(c))).next().or(looks.first())
        };
        let own = if rarity == Rarity::Unique { own() } else { None };
        own.or_else(|| self.icons.get(base)).map(String::as_str)
    }

    pub fn hide(&mut self, hidden: Hidden) {
        self.hidden = hidden;
    }

    /// Whether what other mods pick up for the player counts.
    pub fn count_taken(&mut self, on: bool) {
        self.counts_taken = on;
    }

    pub fn counts_taken(&self) -> bool {
        self.counts_taken
    }

    /// Whether the player left this pickup out.
    pub fn hides(&self, base: &str, name: &str, rarity: Rarity) -> bool {
        (!self.hidden.categories.is_empty() || !self.hidden.items.is_empty())
            && self.hidden.hides(self.category(base, rarity), base, name)
    }

    pub fn category(&self, base: &str, rarity: Rarity) -> Category {
        let in_tree = |folder: &str| base.starts_with(&format!("Metadata/Items/{folder}/"));
        if in_tree("Scarabs") {
            return Category::Scarab;
        }
        let by_class = match self.classes.get(base).map(String::as_str) {
            Some("StackableCurrency" | "Currency" | "DelveSocketableCurrency" | "DelveStackableSocketableCurrency") => {
                Some(Category::Currency)
            }
            Some("DivinationCard") => Some(Category::Card),
            Some("Map" | "MapKey") => Some(Category::Map),
            Some("MapFragment" | "MiscMapItem" | "Breachstone" | "ExpeditionLogbook" | "MemoryLine" | "VaultKey") => {
                Some(Category::Fragment)
            }
            Some(_) => None,
            // Added by a mod, so not in client.db.
            None if in_tree("Currency") => Some(Category::Currency),
            None if in_tree("DivinationCards") => Some(Category::Card),
            None if in_tree("Maps") => Some(Category::Map),
            None if in_tree("MapFragments") => Some(Category::Fragment),
            None => None,
        };
        by_class.unwrap_or(match rarity {
            Rarity::Unique => Category::Unique,
            Rarity::Rare => Category::Rare,
            Rarity::Normal | Rarity::Magic => Category::Other,
        })
    }

    /// Whether the Currency Exchange trades this at all.
    pub fn traded(&self, base: &str) -> bool {
        self.traded.contains(base)
    }

    /// What a chisel's quality raises: "Pack Size".
    pub fn quality(&self, kind: i64) -> Option<&str> {
        let text = self.qualities.get(&kind)?;
        Some(text.strip_prefix("Quality (").and_then(|t| t.strip_suffix(')')).unwrap_or(text))
    }

    /// A modifier as the game words it, a line for each thing it does.
    pub fn mod_lines(&self, stats: &[(String, i64)]) -> Vec<String> {
        self.texts.lines(stats)
    }

    /// A unique's name by its hash.
    pub fn word(&self, hash: u32) -> Option<&str> {
        self.words.get(&hash).map(String::as_str)
    }

    /// What players call a unique with this word.
    pub fn item_name(&self, word: Option<u32>, foulborn: bool) -> Option<String> {
        let name = self.word(word?)?;
        Some(if foulborn { format!("Foulborn {name}") } else { name.into() })
    }
}

impl Areas for GameData {
    fn kind(&self, area: &str) -> AreaKind {
        self.areas.get(area).map_or(AreaKind::Other, |a| a.kind)
    }
}

/// The file of an item's picture. A map's holds only its number or sign, so what it lies on follows after a `+`: the newest
/// league's.
const PICTURE: &str = "v.DDSFile || case when v.IsAtlasOfWorldsMapIcon then ifnull(
    (select '+' || BaseIcon_DDSFile from MapSeries where BaseIcon_DDSFile <> '' order by _row desc limit 1), '') else '' end";

fn colour(base_name: &str) -> Option<&'static [&'static str]> {
    Some(match base_name {
        "Crimson Jewel" | "Ruby Ring" => &["red"],
        "Viridian Jewel" => &["green"],
        "Cobalt Jewel" => &["blue"],
        "Sapphire Ring" => &["sapphire", "blue"],
        "Topaz Ring" => &["topaz", "green"],
        "Prismatic Ring" => &["prismatic"],
        _ => return None,
    })
}

/// LocalExile keeps the file in WAL mode, in which SQLite makes two files beside it even to read. Those are there already
/// while the server runs; without them the file is read as one that nobody changes, so that nothing is left in the folder.
fn open_untouched(path: &Path) -> rusqlite::Result<Connection> {
    let beside = |end: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(end);
        Path::new(&name).exists()
    };
    if beside("-shm") && beside("-wal") {
        return Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY);
    }
    let name = path.to_string_lossy().replace('\\', "/").replace('%', "%25").replace('#', "%23").replace('?', "%3f");
    // A drive's path needs the slash in front; a network path has its own.
    let uri = format!("file://{}{name}?immutable=1", if name.starts_with("//") { "" } else { "/" });
    Connection::open_with_flags(uri, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI)
}

fn flag(row: &rusqlite::Row, column: usize) -> rusqlite::Result<bool> {
    Ok(row.get::<_, Option<i64>>(column)?.unwrap_or(0) != 0)
}

fn pairs<K>(db: &Connection, sql: &str) -> rusqlite::Result<HashMap<K, String>>
where
    K: rusqlite::types::FromSql + Eq + std::hash::Hash,
{
    db.prepare(sql)?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
}

/// A `client.db` with a handful of rows, for tests.
#[cfg(test)]
pub(crate) mod fixture {
    use std::path::Path;

    pub fn write(path: &Path) {
        rusqlite::Connection::open(path)
            .unwrap()
            .execute_batch(
                "create table WorldAreas(_row integer, Id text, Name text, IsTown boolean, IsHideout boolean, IsMapArea boolean);
                 insert into WorldAreas values (0,'1_1_town','Lioneye''s Watch',1,0,0), (1,'Hideout1','Coastal Hideout',0,1,0),
                   (2,'MapWorldsDunes','Dunes',0,0,1), (3,'Delve_Main','Mine',0,0,1), (4,'Incursion_Temple','Temple',0,0,1),
                   (5,'ShaperArena','Arena',0,0,0), (6,'MapWorldsStrand','Strand',0,0,1), (7,'MapWorldsVault','Vault',0,0,1);
                 create table AtlasNode(_row integer, Id text, Area1 integer, Node_DDSFile text);
                 insert into AtlasNode values (0,'a',2,'Art/Dunes.dds'), (1,'b',null,'Art/None.dds'), (2,'c',6,'');
                 create table BaseItemTypes(_row integer, Id text, Name text, ItemVisualIdentity integer, ItemClassesKey integer);
                 insert into BaseItemTypes values (0,'Metadata/Items/Currency/CurrencyModValues','Divine Orb',5,0), (1,'Bare','Bare',null,null),
                   (2,'Metadata/Items/Belts/Belt3','Leather Belt',6,1), (3,'Metadata/Items/Scarabs/ScarabAbyssNew1','Abyss Scarab',null,2),
                   (4,'Metadata/Items/MapFragments/Mortal1','Mortal Grief',null,2), (5,'Metadata/Items/Maps/MapKeyTier16','Map (Tier 16)',11,3),
                   (6,'Metadata/Items/DivinationCards/DivinationCardDoctor','The Doctor',null,4),
                   (7,'Metadata/Items/Currency/CurrencyAddModToRare','Exalted Orb',null,0),
                   (8,'Metadata/Items/Jewels/JewelStr','Crimson Jewel',null,null), (9,'Metadata/Items/Jewels/JewelPrismatic','Prismatic Jewel',null,null);
                 create table UniqueStashLayout(_row integer, WordsKey integer, ItemVisualIdentityKey integer, IsAlternateArt boolean);
                 insert into UniqueStashLayout values (0,0,10,1), (1,0,7,0), (2,1,8,0), (3,1,9,0);
                 create table ItemClasses(_row integer, Id text, Name text);
                 insert into ItemClasses values (0,'StackableCurrency','Stackable Currency'), (1,'Belt','Belts'), (2,'MapFragment','Map Fragments'),
                   (3,'MapKey','Maps'), (4,'DivinationCard','Divination Cards');
                 create table CurrencyExchange(_row integer, Item integer);
                 insert into CurrencyExchange values (0,0), (1,3), (2,4), (3,7);
                 create table ItemVisualIdentity(_row integer, Id text, DDSFile text, IsAtlasOfWorldsMapIcon boolean);
                 create table MapSeries(_row integer, BaseIcon_DDSFile text);
                 insert into MapSeries values (0,'Art/Base.dds'), (1,'Art/Base25.dds');
                 insert into ItemVisualIdentity values (5,'x','Art/2DItems/Currency/CurrencyModValues.dds',0), (6,'y','Art/2DItems/Belts/Belt3.dds',0),
                   (7,'h','Art/2DItems/Belts/Headhunter.dds',0), (8,'b','Art/2DItems/Jewels/BlueGrandSpectrum.dds',0),
                   (9,'r','Art/2DItems/Jewels/RedGrandSpectrum.dds',0), (10,'a','Art/2DItems/Belts/HeadhunterAlt.dds',0),
                   (11,'m','Art/2DItems/Maps/MapNumbers16.dds',1);
                 create table Words(_row integer, Text text, HASH32 integer);
                 insert into Words values (0,'Headhunter',3900067093), (1,'Grand Spectrum',77);
                 create table AlternateQualityTypes(_row integer, Id text, Description text);
                 insert into AlternateQualityTypes values (12,'MapPackSizeQuality','Quality (Pack Size)');
                 create table stat_descriptions(_row integer, block text);
                 insert into stat_descriptions values
                   (0,'description\n\t1 map_monsters_life_+%\n\t2\n\t\t1|# \"{0}% more Monster Life\"\n\t\t#|-1 \"{0}% less Monster Life\" negate 1'),
                   (1,'description\n\t1 map_player_has_level_X_vulnerability\n\t1\n\t\t# \"Players are Cursed with Vulnerability\" reminderstring ReminderTextCurse'),
                   (2,'description\n\t1 map_item_drop_quantity_+%\n\t1\n\t\t# \"{0}% increased Quantity of Items found in this Area\"');",
            )
            .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Rarity;

    fn data() -> GameData {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("client.db");
        fixture::write(&path);
        GameData::open(&path).unwrap()
    }

    #[test]
    fn a_unique_has_its_own_picture() {
        let d = data();
        let belt = |name, rarity| d.icon("Metadata/Items/Belts/Belt3", name, rarity);
        assert_eq!(belt("Headhunter", Rarity::Unique), Some("Art/2DItems/Belts/Headhunter.dds"));
        assert_eq!(belt("Foulborn Headhunter", Rarity::Unique), Some("Art/2DItems/Belts/Headhunter.dds"));
        assert_eq!(belt("Leather Belt", Rarity::Unique), Some("Art/2DItems/Belts/Belt3.dds"), "a unique nobody could name");
        assert_eq!(belt("Headhunter", Rarity::Rare), Some("Art/2DItems/Belts/Belt3.dds"));
    }

    #[test]
    fn a_map_lies_on_the_picture_of_the_newest_league() {
        let icon = data().icon("Metadata/Items/Maps/MapKeyTier16", "Map (Tier 16)", Rarity::Rare).map(String::from);
        assert_eq!(icon.as_deref(), Some("Art/2DItems/Maps/MapNumbers16.dds+Art/Base25.dds"));
    }

    #[test]
    fn a_unique_with_several_pictures_goes_by_the_colour_of_its_base() {
        let d = data();
        let jewel = |base: &str| d.icon(base, "Grand Spectrum", Rarity::Unique);
        assert_eq!(jewel("Metadata/Items/Jewels/JewelStr"), Some("Art/2DItems/Jewels/RedGrandSpectrum.dds"));
        assert_eq!(jewel("Metadata/Items/Jewels/JewelPrismatic"), Some("Art/2DItems/Jewels/BlueGrandSpectrum.dds"));
    }

    #[test]
    fn kinds_of_areas() {
        let d = data();
        let expect = [
            ("1_1_town", AreaKind::Haven),
            ("Hideout1", AreaKind::Haven),
            ("MapWorldsDunes", AreaKind::Map),
            ("Delve_Main", AreaKind::Other),
            ("Incursion_Temple", AreaKind::Other),
            ("ShaperArena", AreaKind::Other),
            ("NotThere", AreaKind::Other),
        ];
        for (area, kind) in expect {
            assert_eq!(d.kind(area), kind, "{area}");
        }
    }

    #[test]
    fn names_and_pictures() {
        let d = data();
        assert_eq!(d.area_name("MapWorldsDunes"), Some("Dunes"));
        assert_eq!(d.area_name("NotThere"), None);
        assert_eq!(d.rune("MapWorldsDunes"), Some("Art/Dunes.dds"));
        assert_eq!(d.rune("MapWorldsStrand"), None, "an empty path is no picture");
        assert_eq!(d.rune("MapWorldsVault"), None);
        assert_eq!(
            d.icon("Metadata/Items/Currency/CurrencyModValues", "", Rarity::Normal),
            Some("Art/2DItems/Currency/CurrencyModValues.dds")
        );
        assert_eq!(d.icon("Bare", "", Rarity::Normal), None);
        assert_eq!(d.icon("Metadata/Items/Mods/added-by-a-mod", "", Rarity::Normal), None);
        assert_eq!(d.word(3900067093), Some("Headhunter"));
        assert_eq!(d.word(1), None);
    }

    #[test]
    fn categories() {
        use Rarity::{Magic, Normal, Rare, Unique};
        let d = data();
        let expect = [
            ("Metadata/Items/Currency/CurrencyModValues", Normal, Category::Currency),
            ("Metadata/Items/Scarabs/ScarabAbyssNew1", Normal, Category::Scarab),
            ("Metadata/Items/MapFragments/Mortal1", Normal, Category::Fragment),
            ("Metadata/Items/Maps/MapKeyTier16", Rare, Category::Map),
            ("Metadata/Items/DivinationCards/DivinationCardDoctor", Normal, Category::Card),
            ("Metadata/Items/Belts/Belt3", Unique, Category::Unique),
            ("Metadata/Items/Belts/Belt3", Rare, Category::Rare),
            ("Metadata/Items/Belts/Belt3", Magic, Category::Other),
            // Items of other mods are not in client.db: their place in the game's tree tells.
            ("Metadata/Items/Scarabs/Mods/some-mod/Scarab", Normal, Category::Scarab),
            ("Metadata/Items/Currency/Mods/some-mod/Orb", Normal, Category::Currency),
            ("Metadata/Items/Odd/Thing", Normal, Category::Other),
        ];
        for (base, rarity, category) in expect {
            assert_eq!(d.category(base, rarity), category, "{base}");
        }
    }

    #[test]
    fn words_of_a_map() {
        let d = data();
        assert_eq!((d.quality(12), d.quality(99)), (Some("Pack Size"), None));
        assert_eq!(d.mod_lines(&[("map_monsters_life_+%".into(), 40)]), ["40% more Monster Life"]);
    }

    #[test]
    fn what_the_exchange_trades() {
        let d = data();
        assert!(d.traded("Metadata/Items/Currency/CurrencyModValues"));
        assert!(!d.traded("Metadata/Items/Belts/Belt3"));
        assert!(!d.traded("Metadata/Items/Currency/Mods/some-mod/Orb"));
    }

    /// LocalExile keeps it in WAL mode, where even a read-only connection makes files beside it.
    #[test]
    fn reading_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("100% #1 Łódź?".replace('?', ""));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("client.db");
        fixture::write(&path);
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "journal_mode", "wal").unwrap();
        drop(db);
        let files = || std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>();
        assert_eq!(files(), ["client.db"]);
        assert_eq!(GameData::open(&path).unwrap().area_name("MapWorldsDunes"), Some("Dunes"));
        assert_eq!(files(), ["client.db"]);
    }

    #[test]
    fn what_a_running_server_just_wrote_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("client.db");
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "journal_mode", "wal").unwrap();
        fixture::write(&path);
        assert_eq!(GameData::open(&path).unwrap().area_name("MapWorldsDunes"), Some("Dunes"));
        drop(db);
    }

    #[test]
    fn a_wrong_file_is_an_error() {
        assert!(GameData::open(Path::new("Z:/nowhere/client.db")).is_err());
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("client.db"), "not a database at all, just some text").unwrap();
        assert!(GameData::open(&dir.path().join("client.db")).is_err());
    }

    #[test]
    #[ignore = "needs LocalExile"]
    fn reads_the_real_client_db() {
        let root = std::env::var("TRACKER_LOCALEXILE").expect("set TRACKER_LOCALEXILE");
        let d = GameData::open(&Path::new(&root).join("data/client.db")).unwrap();
        assert_eq!(d.kind("MapWorldsDunes"), AreaKind::Map);
        assert_eq!(d.area_name("MapWorldsDunes"), Some("Dunes"));
        assert!(d.rune("MapWorldsDunes").unwrap().ends_with("Dunes.dds"));
        assert_eq!(d.word(3900067093), Some("Headhunter"));
        assert_eq!(
            d.icon("Metadata/Items/Currency/CurrencyModValues", "", Rarity::Normal),
            Some("Art/2DItems/Currency/CurrencyModValues.dds")
        );
        assert_eq!(d.category("Metadata/Items/Scarabs/ScarabDomination4", Rarity::Normal), Category::Scarab);
        assert_eq!(d.category("Metadata/Items/Expedition/ExpeditionLogbook", Rarity::Magic), Category::Fragment);
        assert!(d.traded("Metadata/Items/Scarabs/ScarabDomination4"));
        assert!(!d.traded("Metadata/Items/Rings/Ring15"));
        assert_eq!(d.quality(12), Some("Pack Size"));
        let lines = |stats: &[(&str, i64)]| d.mod_lines(&stats.iter().map(|(id, v)| ((*id).into(), *v)).collect::<Vec<_>>());
        assert_eq!(lines(&[("map_monsters_life_+%", 40), ("map_item_drop_quantity_+%", 13)]), ["40% more Monster Life"]);
        assert_eq!(lines(&[("map_projectile_speed_+%", 25)]), ["Projectiles move at 25% increased Speed"]);
    }
}
