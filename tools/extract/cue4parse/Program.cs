// dr-extract: exports the Dwarven Realms data the planner needs, from the player's own game files.
//
// usage:
//   dr-extract game <gameDir> <outRoot> --usmap <file> [--build <id>] [--cache <dir>] [--partial]
//       Reads <gameDir>/ProjectAlpha/Content/Paks and writes <outRoot>/data/extracted and <outRoot>/data/assets
//       (the layout dr-core's GameData reads): FORMAT 3 for the old content layout (EasySurvivalRPG/..., up to
//       build 24115719), FORMAT 4 for the new one (DwarvenRealms/..., see GameExport4). <outRoot> is replaced.
//       Progress goes to stdout as one JSON object per line:
//       {"step":"tables","done":12,"total":340}, then {"step":"done"}; a fatal error is {"error":"..."} and exit 1.
//       Oodle (the pak compression) is downloaded once into --cache and checked against a SHA-256.
//       --partial (FORMAT 4, developer mode): keep going when tables cannot be read with these mappings.
//   dr-extract dumper install|remove|status <gameDir>
//       Installs RE-UE4SS (latest experimental release, checked against GitHub's SHA-256) with the DRDump mod in
//       the game, which writes the mappings (.usmap) once a character is loaded; or removes what it installed.
//   dr-extract <root> <outDir> <filters> [json|assets]
//       Developer mode used by tools/extract/extract.sh, on files unpacked by repak.
//       <filters>: comma-separated substrings of package paths, or @file with one per line.
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using CUE4Parse.Compression;
using CUE4Parse.FileProvider;
using CUE4Parse.MappingsProvider.Usmap;
using CUE4Parse.UE4.Assets.Exports.Engine;
using CUE4Parse.UE4.Assets.Exports.Engine.Font;
using CUE4Parse.UE4.Assets.Exports.Texture;
using CUE4Parse.UE4.Localization;
using CUE4Parse.UE4.Readers;
using CUE4Parse.UE4.Versions;
using CUE4Parse_Conversion.Options;
using CUE4Parse_Conversion.Textures;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using OodleDotNet;

if (args.Length > 0 && args[0] == "game") return GameExport.Run(args[1..]);
if (args.Length > 0 && args[0] == "dumper") return Dumper.Run(args[1..]);
return Legacy.Run(args);

/// The engine version the game was built with, which CUE4Parse needs to read its packages.
/// The UE4SS dumper names its mappings "ProjectAlpha-<engine major.minor.patch>-<changelist>...usmap", so the
/// version comes from the mappings file name. DR_UE_VERSION (e.g. "5.8") overrides it; a renamed file falls back
/// to UE 5.3, the engine of the game's stable branch up to build 24115719.
static class Engine {
  public static VersionContainer FromUsmap(string usmap) {
    var v = Environment.GetEnvironmentVariable("DR_UE_VERSION");
    if (string.IsNullOrEmpty(v) && usmap != null) {
      var m = System.Text.RegularExpressions.Regex.Match(Path.GetFileName(usmap), @"-(\d+)\.(\d+)\.\d+-");
      if (m.Success) v = $"{m.Groups[1].Value}.{m.Groups[2].Value}";
    }
    var game = EGame.GAME_UE5_3;
    if (!string.IsNullOrEmpty(v) && Enum.TryParse<EGame>("GAME_UE" + v.Replace('.', '_'), out var g)) game = g;
    return new VersionContainer(game);
  }
}

static class Legacy {
  public static int Run(string[] args) {
    var root = args[0]; var outDir = args[1];
    var filters = args[2].StartsWith("@") ? File.ReadAllLines(args[2][1..]).Where(l => l.Length > 0).ToArray() : args[2].Split(',');
    var mode = args.Length > 3 ? args[3] : "json";

    var usmap = Environment.GetEnvironmentVariable("USMAP") is string m && File.Exists(m) ? m : null;
    // In Docker the mappings are mounted as /map.usmap: extract.sh passes the original name in USMAP_NAME.
    var provider = new DefaultFileProvider(root, SearchOption.AllDirectories, Engine.FromUsmap(Environment.GetEnvironmentVariable("USMAP_NAME") ?? usmap));
    if (usmap != null) provider.MappingsContainer = new FileUsmapTypeMappingsProvider(usmap);
    provider.ReadScriptData = true;
    provider.Initialize();
    provider.Mount();

    var exact = new HashSet<string>(filters.Where(f => f.EndsWith(".uasset")), StringComparer.OrdinalIgnoreCase);
    bool Wanted(string k) => exact.Contains(k) || filters.Any(f => !f.EndsWith(".uasset") && k.Contains(f, StringComparison.OrdinalIgnoreCase));

    int ok = 0, fail = 0;
    foreach (var f in provider.Files.Keys.Where(Wanted).ToList()) {
      try {
        if (mode == "assets") {
          if (!f.EndsWith(".uasset")) continue;
          foreach (var e in provider.LoadPackage(f).GetExports()) {
            var basePath = Path.Combine(outDir, Path.ChangeExtension(f, null));
            if (e is UTexture tex) {
              var bmp = tex.Decode(ETexturePlatform.DesktopMobile);
              if (bmp == null) continue;
              var bytes = TextureEncoder.Encode(bmp, ETextureFormat.Png, false, out var ext, 100);
              Directory.CreateDirectory(Path.GetDirectoryName(basePath));
              File.WriteAllBytes(basePath + ".png", bytes); ok++;
            } else if (e is UFontFace face && face.FontFaceData?.Data is byte[] data && data.Length > 0) {
              Directory.CreateDirectory(Path.GetDirectoryName(basePath));
              File.WriteAllBytes(basePath + ".ttf", data); ok++;
            }
          }
          continue;
        }
        object obj;
        if (f.EndsWith(".locres")) obj = new FTextLocalizationResource(new FByteArchive(f, provider.Files[f].Read()));
        else if (f.EndsWith(".uasset")) obj = provider.LoadPackage(f).GetExports();
        else continue;
        var p = Path.Combine(outDir, f.Replace(".uasset", ".json").Replace(".locres", ".locres.json"));
        Directory.CreateDirectory(Path.GetDirectoryName(p));
        File.WriteAllText(p, JsonConvert.SerializeObject(obj, Formatting.Indented)); ok++;
      } catch (Exception e) { fail++; if (fail < 8) Console.WriteLine($"FAIL {f}: {e.Message}"); }
    }
    Console.WriteLine($"ok={ok} fail={fail}");
    return 0;
  }
}

/// The whole extraction for the app: what tools/extract/extract.sh, anims.py, skilltree.py and textures.py do,
/// read straight from the game's pak.
static class GameExport {
  const string Content = "ProjectAlpha/Content/";

  // Folders the stat code and the UI read from (the ones extract.sh unpacks).
  static readonly string[] Roots = [
    "EasySurvivalRPG/Blueprints/", "EasySurvivalRPG/Pets/", "EasySurvivalRPG/Skins/", "StylizedTigerMount/Blueprints/",
    "Blueprints/", "ElementalInfusion/", "LocalizationSource/", "Localization/",
  ];
  static readonly string[] Tables = ["/DT_", "LocalizationSource/", "/Game.locres", "/STR_", "/E_"];
  // Blueprints whose bytecode holds the stat formulas.
  static readonly string[] Blueprints = [
    "/BP_AttributesComponent.", "/BP_Character_Player.", "/BP_Character_Base.", "/BP_PlayerManagerComponent.", "/BP_GameLibrary.",
    "/BP_ItemsLibrary.", "/UI_Character.", "/BP_PlayerStanceSkillManagerComponent.", "/UI_ItemToolTip.", "/BP_StatusEffect_Base.",
    "/BP_AbilitySystemComponent.", "/BP_RaceManager.", "/BP_PetManager.", "/BP_ContainerComponent.", "/BP_EquipmentComponent.",
    "/BP_HotbarComponent.", "/BP_PlayerController.", "/BP_PotionManager.", "/UI_CharInfo_Cards_Grid.", "/BP_RuptureOrbsComponent.",
  ];
  const string SkillTreeWidget = "EasySurvivalRPG/Blueprints/UserInterface/SkillTree_S3/UI_SkillTree_S4realzies.uasset";
  // The elven tree (the elven harp): its slots name the DT_Skills_Crafting_S24 rows the game offers.
  const string ElvenTreeWidget = "EasySurvivalRPG/Blueprints/DataTables/StanceSkills/UI_CraftingSkillTree_S24.uasset";
  /// Version of the extracted data's layout. dr-core asks for a new extraction below its DATA_FORMAT.
  const int Format = 3;
  internal static readonly string[] AnimFolders = ["Combat_Animations/WeaponBasicAttacks/", "UnarmedAutoAttacks/"];
  // Whole texture folders: UI chrome (slot silhouettes, rarity backgrounds, frames) and item modifier icons.
  static readonly string[] TextureFolders = ["EasySurvivalRPG/Textures/UI/", "EasySurvivalRPG/Textures/Fonts/", "EasySurvivalRPG/Blueprints/Equipment_Modifiers/"];
  static readonly string[] Fonts = ["CormorantUnicase-Bold", "MasonSanAltBol", "Petrona-VariableFont_wght", "AlegreyaSans-Bold"];

  public static int Run(string[] a) {
    try {
      if (a.Length < 2) throw new ArgumentException("usage: dr-extract game <gameDir> <outRoot> --usmap <file> [--build <id>] [--cache <dir>]");
      string gameDir = a[0], outRoot = Path.GetFullPath(a[1]);
      string Opt(string name) { var i = Array.IndexOf(a, name); return i >= 0 && i + 1 < a.Length ? a[i + 1] : null; }
      var usmap = Opt("--usmap") ?? throw new ArgumentException("--usmap is required: the game cooks its assets without property names");
      var cache = Opt("--cache") ?? Path.Combine(Path.GetTempPath(), "dr-extract");
      var build = Opt("--build") ?? SteamBuild(gameDir) ?? "unknown";
      var paks = Path.Combine(gameDir, "ProjectAlpha", "Content", "Paks");
      if (!Directory.Exists(paks)) throw new DirectoryNotFoundException($"no ProjectAlpha/Content/Paks folder in {gameDir}");
      if (!File.Exists(usmap)) throw new FileNotFoundException($"mappings file not found: {usmap}");

      Step("oodle");
      OodleHelper.Initialize(new Oodle(OodleLibrary(cache)));

      Step("mount");
      var provider = new DefaultFileProvider(paks, SearchOption.TopDirectoryOnly, Engine.FromUsmap(usmap));
      provider.MappingsContainer = new FileUsmapTypeMappingsProvider(usmap);
      provider.ReadScriptData = true;
      provider.Initialize();
      provider.Mount();
      var keys = provider.Files.Keys.Where(k => k.StartsWith(Content, StringComparison.OrdinalIgnoreCase)).ToList();
      if (keys.Count == 0) throw new InvalidDataException($"no game files found in {paks}");
      string Rel(string k) => k[Content.Length..];

      var tmp = outRoot + ".partial";
      if (Directory.Exists(tmp)) Directory.Delete(tmp, true);
      var extracted = Path.Combine(tmp, "data", "extracted");
      var assets = Path.Combine(tmp, "data", "assets");

      // The game moved all its content under DwarvenRealms/ with build 27085696 (UE 5.8, stat code in C++).
      var format = keys.Any(k => Rel(k).StartsWith("DwarvenRealms/", StringComparison.OrdinalIgnoreCase))
        ? GameExport4.Run(provider, keys, extracted, assets, a.Contains("--partial"))
        : Format3(provider, keys, extracted, assets, Rel);

      File.WriteAllText(Path.Combine(extracted, "FORMAT"), $"{format}\n");
      File.WriteAllText(Path.Combine(extracted, "BUILD"), $"build {build}\n");
      if (Directory.Exists(outRoot)) Directory.Delete(outRoot, true);
      Directory.CreateDirectory(Path.GetDirectoryName(outRoot));
      Directory.Move(tmp, outRoot);
      Emit(new JObject { ["step"] = "done", ["build"] = build, ["format"] = format });
      return 0;
    } catch (Exception e) {
      Emit(new JObject { ["error"] = e.Message });
      return 1;
    }
  }

  /// The old content layout (EasySurvivalRPG/...): tables, stat blueprints, attack animations, tree widgets.
  static int Format3(DefaultFileProvider provider, List<string> keys, string extracted, string assets, Func<string, string> Rel) {
      bool InRoots(string k) => Roots.Any(r => Rel(k).StartsWith(r, StringComparison.OrdinalIgnoreCase));
      bool Matches(string k, string[] filters) => filters.Any(f => k.Contains(f, StringComparison.OrdinalIgnoreCase));
      bool Exportable(string k) => k.EndsWith(".uasset") || k.EndsWith(".locres");

      ExportJson(provider, keys.Where(k => Exportable(k) && InRoots(k) && Matches(k, Tables)).ToList(), Path.Combine(extracted, "tables"), "tables", Rel);
      ExportJson(provider, keys.Where(k => Exportable(k) && InRoots(k) && Matches(k, Blueprints)).ToList(), Path.Combine(extracted, "blueprints"), "blueprints", Rel);

      Step("animations");
      var tables = Path.Combine(extracted, "tables");
      var montages = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
      foreach (var row in Rows(tables, "EasySurvivalRPG/Blueprints/Misc/WeaponAttacksSystem/DT_WeaponAttacks.json"))
        foreach (var anim in ((JObject)row.Value).Properties().Where(p => p.Name.StartsWith("Animation")).Select(p => p.Value).OfType<JObject>())
          foreach (var p in anim.Properties().Where(p => p.Name.StartsWith("Anim") && p.Value is JObject))
            if (At(p.Value, "ObjectPath")?.ToString() is string path && path.StartsWith("/Game/")) montages.Add(Content + path.Split('.')[0]["/Game/".Length..] + ".uasset");
      var animKeys = keys.Where(k => montages.Contains(k) || (k.EndsWith(".uasset") && AnimFolders.Any(f => Rel(k).StartsWith(f, StringComparison.OrdinalIgnoreCase)))).ToList();
      var anims = new SortedDictionary<string, JObject>(StringComparer.Ordinal);
      Each(animKeys, "animations", k => {
        if (AnimEntry(Exports(provider, k)) is JObject entry) anims["/Game/" + Path.ChangeExtension(Rel(k), null)] = entry;
      });
      Write(Path.Combine(extracted, "attack_anims.json"), new JObject(anims.Select(kv => new JProperty(kv.Key, kv.Value))));

      Step("skill_tree");
      Write(Path.Combine(extracted, "skill_tree.json"), SkillTree(Exports(provider, Content + SkillTreeWidget)));
      Step("elven_tree");
      Write(Path.Combine(extracted, "elven_tree.json"), ElvenTree(Exports(provider, Content + ElvenTreeWidget)));

      ExportTextures(provider, TexturePaths(tables, keys, Rel), assets, Rel);
      Step("fonts");
      Directory.CreateDirectory(Path.Combine(assets, "fonts"));
      foreach (var f in Fonts) {
        var k = $"{Content}EasySurvivalRPG/Textures/Fonts/{f}.ufont";
        if (provider.Files.TryGetValue(k, out var file)) File.WriteAllBytes(Path.Combine(assets, "fonts", f + ".ttf"), file.Read());
        else Warn($"font not found: {k}");
      }
      return Format;
  }

  /// Each texture package as `<assets>/<Content path>.webp` (other exports, like materials, are skipped).
  internal static void ExportTextures(DefaultFileProvider provider, List<string> textures, string assets, Func<string, string> rel) =>
    Each(textures, "textures", k => {
      foreach (var e in provider.LoadPackage(k).GetExports()) {
        if (e is not UTexture tex) continue;
        var bmp = tex.Decode(ETexturePlatform.DesktopMobile);
        if (bmp == null) continue;
        var bytes = TextureEncoder.Encode(bmp, ETextureFormat.Webp, false, out _, 90);
        var dst = Path.Combine(assets, Path.ChangeExtension(rel(k), ".webp"));
        Directory.CreateDirectory(Path.GetDirectoryName(dst));
        File.WriteAllBytes(dst, bytes);
      }
    });

  internal static void Emit(JObject o) { Console.Out.WriteLine(o.ToString(Formatting.None)); Console.Out.Flush(); }
  internal static void Step(string step) => Emit(new JObject { ["step"] = step });
  internal static void Warn(string message) => Emit(new JObject { ["warn"] = message });

  /// Runs `work` on each key, reporting progress about every 2%. A file that fails is reported and skipped;
  /// more than 5% failures is fatal (wrong mappings for this game build, most likely).
  internal static void Each(List<string> keys, string step, Action<string> work) {
    int done = 0, failed = 0, every = Math.Max(1, keys.Count / 50);
    Emit(new JObject { ["step"] = step, ["done"] = 0, ["total"] = keys.Count });
    foreach (var k in keys) {
      try { work(k); } catch (Exception e) {
        failed++;
        if (failed <= 5) Warn($"{k}: {e.Message}");
      }
      if (++done % every == 0 || done == keys.Count) Emit(new JObject { ["step"] = step, ["done"] = done, ["total"] = keys.Count });
    }
    if (failed > Math.Max(3, keys.Count / 20))
      throw new InvalidDataException($"{failed} of {keys.Count} {step} files could not be read: the mappings (.usmap) probably do not match this game build");
  }

  static void ExportJson(DefaultFileProvider provider, List<string> keys, string outDir, string step, Func<string, string> rel) =>
    Each(keys, step, k => {
      object obj = k.EndsWith(".locres") ? new FTextLocalizationResource(new FByteArchive(k, provider.Files[k].Read())) : provider.LoadPackage(k).GetExports();
      var p = Path.Combine(outDir, rel(k).Replace(".uasset", ".json").Replace(".locres", ".locres.json"));
      Directory.CreateDirectory(Path.GetDirectoryName(p));
      File.WriteAllText(p, LegacyPaths(JsonConvert.SerializeObject(obj, Formatting.Indented)));
    });

  static readonly System.Text.RegularExpressions.Regex ResolvedPath = new("\"ObjectPath\": \"ProjectAlpha/Content/([^\"]+?)\\.\\d+\"");

  /// CUE4Parse writes a reference to a package it can read as "ProjectAlpha/Content/<path>.<export index>", and
  /// one it cannot read as "/Game/<path>". extract.sh exports the tables and blueprints with only the Roots folders
  /// unpacked, and dr-core expects that: references outside Roots keep the "/Game/<path>" form.
  static string LegacyPaths(string json) => ResolvedPath.Replace(json, m =>
    Roots.Any(r => m.Groups[1].Value.StartsWith(r, StringComparison.OrdinalIgnoreCase)) ? m.Value : $"\"ObjectPath\": \"/Game/{m.Groups[1].Value}\"");

  internal static JArray Exports(DefaultFileProvider provider, string key) => JArray.Parse(JsonConvert.SerializeObject(provider.LoadPackage(key).GetExports()));

  internal static void Write(string path, JToken value) {
    Directory.CreateDirectory(Path.GetDirectoryName(path));
    File.WriteAllText(path, value.ToString(Formatting.Indented));
  }

  static IEnumerable<JProperty> Rows(string tables, string rel) {
    var path = Path.Combine(tables, rel);
    if (!File.Exists(path)) return [];
    return (At(JArray.Parse(File.ReadAllText(path)).FirstOrDefault(), "Rows") as JObject)?.Properties() ?? [];
  }

  /// `t[a][b]...`, or null where a step is not an object (Python's `(x.get(a) or {}).get(b)`).
  internal static JToken At(JToken t, params string[] path) {
    foreach (var k in path) t = (t as JObject)?[k];
    return t;
  }
  static JObject Obj(JToken t) => t is JObject o && o.HasValues ? o : null;

  static bool IsNumber(JToken t) => t != null && (t.Type == JTokenType.Float || t.Type == JTokenType.Integer);
  static double Num(JToken t, double fallback) => IsNumber(t) ? t.Value<double>() : fallback;

  /// Timing of one attack animation (port of anims.py): length, rate, the FinishAbility notify (weapon skills:
  /// when the next attack can start) and the start of the ContinueAttack window (basic combos: the next hit).
  internal static JObject AnimEntry(JArray exports) {
    var seq = exports.OfType<JObject>().FirstOrDefault(e => e["Type"]?.ToString() == "AnimSequence");
    if (seq == null) return null;
    var byName = new Dictionary<string, JObject>();
    foreach (var e in exports.OfType<JObject>()) if (e["Name"]?.ToString() is string n) byName[n] = e;
    var p = seq["Properties"] as JObject ?? [];
    double length = Num(p["SequenceLength"], 0.0);
    var entry = new JObject { ["length"] = length, ["rate"] = Num(p["RateScale"], 1.0) };
    double? finish = null, cont = null;
    foreach (var n in (p["Notifies"] as JArray ?? []).OfType<JObject>()) {
      var link = n["LinkValue"];
      if (!IsNumber(link)) continue;
      var t = link.Value<double>();
      var reference = Obj(n["Notify"]) ?? Obj(n["NotifyStateClass"]);
      var name = reference?["ObjectName"]?.ToString() ?? "";
      if (name.Contains("FinishAbility")) finish = Math.Min(finish ?? t, t);
      if (name.Contains("NotifyState_ContinueAttack")) {
        var obj = byName.GetValueOrDefault(name.Split(':')[^1].TrimEnd('\''));
        var next = At(obj, "Properties", "NextAnim") as JObject ?? [];
        var anim = next.Properties().FirstOrDefault(x => x.Name.StartsWith("Anim"))?.Value as JObject;
        if (anim?["ObjectPath"]?.ToString() is string path && path.Length > 0 && (cont == null || t < cont)) {
          cont = t;
          entry["continue"] = t;
          entry["next"] = GamePath(path);
          entry["next_play_rate"] = next.Properties().FirstOrDefault(x => x.Name.StartsWith("InPlayRate"))?.Value ?? 1.0;
          entry["next_attack_speed"] = next.Properties().FirstOrDefault(x => x.Name.StartsWith("AffectedByAttackSpeed"))?.Value ?? true;
        }
      }
    }
    entry["finish"] = finish ?? length;
    return new JObject(entry.Properties().OrderBy(x => x.Name, StringComparer.Ordinal));
  }

  static string GamePath(string p) {
    p = p.Split('.')[0];
    var i = p.IndexOf("Content/", StringComparison.Ordinal);
    return i >= 0 ? "/Game/" + p[(i + "Content/".Length)..] : p;
  }

  /// Main skill tree layout (port of skilltree.py). Each node widget sits in a CanvasPanelSlot (top-left offset,
  /// auto size = NodeSize). Slot names repeat across canvases, so each node's slot is found by its content.
  static JObject SkillTree(JArray objs) {
    const double defaultSize = 30.0; // NodeSize of the UI_SkillTreeNode_Base / _DropDown class defaults
    var slots = new Dictionary<string, JObject>();
    foreach (var o in objs.OfType<JObject>().Where(o => o["Type"]?.ToString() == "CanvasPanelSlot")) {
      var content = At(o, "Properties", "Content", "ObjectName")?.ToString() ?? "";
      slots[content.Split('.')[^1].TrimEnd('\'')] = o["Properties"] as JObject ?? [];
    }
    var nodes = new JArray();
    foreach (var o in objs.OfType<JObject>()) {
      var kind = o["Type"]?.ToString() switch { "UI_SkillTreeNode_Base_C" => "base", "UI_SkillTreeNode_DropDown_C" => "dropdown", _ => null };
      if (kind == null) continue;
      var p = o["Properties"] as JObject ?? [];
      var slot = slots.GetValueOrDefault(o["Name"]?.ToString() ?? "") ?? [];
      var off = At(slot, "LayoutData", "Offsets") as JObject ?? [];
      var size = p["NodeSize"] as JObject ?? [];
      nodes.Add(new JObject {
        ["id"] = o["Name"],
        ["kind"] = kind,
        ["x"] = Num(off["Left"], 0.0),
        ["y"] = Num(off["Top"], 0.0),
        ["w"] = Num(size["X"], defaultSize),
        ["h"] = Num(size["Y"], defaultSize),
        ["root"] = p["IsRootNode"]?.Type == JTokenType.Boolean && p["IsRootNode"].Value<bool>(),
        ["links"] = p["ConnectedNodes"] ?? new JArray(),
        ["category"] = At(p, "Category", "RowName") ?? JValue.CreateNull(),
      });
    }
    if (nodes.Count == 0) throw new InvalidDataException("no skill tree node found in UI_SkillTree_S4realzies");
    return new JObject { ["nodes"] = nodes };
  }

  /// Elven tree slots (port of elventree.py): each UI_SkillSlot names its skill row; its CanvasPanelSlot (found by
  /// content, slot names repeat) gives its position. The table has rows the tree does not show.
  static JObject ElvenTree(JArray objs) {
    var slots = new Dictionary<string, JObject>();
    foreach (var o in objs.OfType<JObject>().Where(o => o["Type"]?.ToString() == "CanvasPanelSlot")) {
      var content = At(o, "Properties", "Content", "ObjectName")?.ToString() ?? "";
      slots[content.Split('.')[^1].TrimEnd('\'')] = o["Properties"] as JObject ?? [];
    }
    var outSlots = new JArray();
    foreach (var o in objs.OfType<JObject>().Where(o => o["Type"]?.ToString() == "UI_SkillSlot_C")) {
      var row = At(o, "Properties", "SkillHandle", "RowName")?.ToString();
      if (string.IsNullOrEmpty(row) || row == "None") continue;
      var off = At(slots.GetValueOrDefault(o["Name"]?.ToString() ?? ""), "LayoutData", "Offsets") as JObject ?? [];
      outSlots.Add(new JObject { ["id"] = o["Name"], ["row"] = row, ["x"] = Num(off["Left"], 0.0), ["y"] = Num(off["Top"], 0.0) });
    }
    if (outSlots.Count == 0) throw new InvalidDataException("no skill slot found in UI_CraftingSkillTree_S24");
    return new JObject { ["slots"] = outSlots };
  }

  /// The textures the planner UI shows (port of textures.py): icons of item attributes, abilities, weapon
  /// attacks, skills, status effects, rupture fortunes, equipment and resources, plus whole UI folders.
  static List<string> TexturePaths(string tables, List<string> keys, Func<string, string> rel) {
    var wanted = new HashSet<string> { "/Game/EasySurvivalRPG/Textures/New_Icons/dwarven-heart" };
    void Icons(JToken o) {
      if (o is JObject obj) {
        foreach (var p in obj.Properties()) {
          if (p.Name.StartsWith("Icon") && p.Value is JObject v && v["ObjectPath"]?.ToString() is string path && path.Length > 0) wanted.Add(path);
          Icons(p.Value);
        }
      } else if (o is JArray arr) foreach (var v in arr) Icons(v);
    }
    void Table(string r) { foreach (var row in Rows(tables, r)) Icons(row.Value); }
    Table("EasySurvivalRPG/Blueprints/DataTables/GeneratedItems/DT_Base_Item_Attributes.json");
    Table("EasySurvivalRPG/Blueprints/Abilities/SkillAbilities/Localized/DT_PlayerAbilities.json");
    Table("EasySurvivalRPG/Blueprints/Misc/WeaponAttacksSystem/DT_WeaponAttacks.json");
    Table("EasySurvivalRPG/Blueprints/UserInterface/SkillTree_S3/SkillDataTables/DT_GENERATED_SkillTree_Main.json");
    var stance = Path.Combine(tables, "EasySurvivalRPG/Blueprints/DataTables/StanceSkills");
    if (Directory.Exists(stance))
      foreach (var f in Directory.GetFiles(stance, "DT_*Skills*.json").OrderBy(f => f, StringComparer.Ordinal)) Table(Path.GetRelativePath(tables, f));
    Table("EasySurvivalRPG/Blueprints/DataTables/StanceSkills/Localized/DT_Skills_Crafting_S24.json");
    Table("EasySurvivalRPG/Blueprints/DataTables/LocalizedDataTables/DT_StatusEffects.json");
    Table("EasySurvivalRPG/Blueprints/Zones/Fortune/Data/DT_RuptureFortunes.json");
    foreach (var row in Rows(tables, "EasySurvivalRPG/Blueprints/DataTables/DT_Items.json")) {
      var tags = string.Concat(((JObject)row.Value).Properties().Where(p => p.Name.StartsWith("ItemTags")).Select(p => p.Value.ToString(Formatting.None)));
      if (tags.Contains("Items.Equipment") || tags.Contains("Items.Weapon") || tags.Contains("Items.Resource")) Icons(row.Value);
    }

    var all = new HashSet<string>(keys, StringComparer.OrdinalIgnoreCase);
    var outSet = new SortedSet<string>(StringComparer.Ordinal);
    // References are `/Game/A/B.B`, or `ProjectAlpha/Content/A/B.0` for assets inside the exported folders.
    foreach (var p in wanted) {
      var path = p.Split('.')[0];
      var rest = path.StartsWith("/Game/") ? path["/Game/".Length..] : path.StartsWith(Content) ? path[Content.Length..] : null;
      if (rest != null && all.Contains(Content + rest + ".uasset")) outSet.Add(Content + rest + ".uasset");
    }
    string[] skip = ["BP_", "UI_", "DT_", "STR_", "E_"];
    foreach (var k in keys)
      if (k.EndsWith(".uasset") && TextureFolders.Any(d => rel(k).StartsWith(d, StringComparison.OrdinalIgnoreCase)) && !skip.Any(s => Path.GetFileName(k).StartsWith(s)))
        outSet.Add(k);
    return [.. outSet];
  }

  /// Build id from the Steam manifest next to the game folder (steamapps/appmanifest_2015240.acf).
  static string SteamBuild(string gameDir) {
    try {
      var acf = Path.Combine(gameDir, "..", "..", "appmanifest_2015240.acf");
      if (!File.Exists(acf)) return null;
      foreach (var line in File.ReadLines(acf)) {
        var parts = line.Split('"', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries).Where(s => s.Length > 0).ToArray();
        if (parts.Length >= 2 && parts[0] == "buildid") return parts[1];
      }
    } catch (IOException) { }
    return null;
  }

  // Oodle 2.9.10 from the OodleUE mirror of Epic's SDK (the build repak uses), checked against its SHA-256.
  const string OodleUrl = "https://github.com/WorkingRobot/OodleUE/raw/refs/heads/main/Engine/Source/Programs/Shared/EpicGames.Oodle/Sdk/2.9.10/";

  static string OodleLibrary(string cacheDir) {
    var (path, name, sha) =
      OperatingSystem.IsWindows() ? ("win/redist", "oo2core_9_win64.dll", "6f5d41a7892ea6b2db420f2458dad2f84a63901c9a93ce9497337b16c195f457")
      : OperatingSystem.IsMacOS() ? ("mac/lib", "liboo2coremac64.2.9.10.dylib", "b09af35f6b84a61e2b6488495c7927e1cef789b969128fa1c845e51a475ec501")
      : RuntimeInformation.ProcessArchitecture == Architecture.Arm64 ? ("linuxarm/lib", "liboo2corelinuxarm64.so.9", "161a8ecca8cc2d4ea6469779c2cc529ed5bb2765d99466273c29fdbef4657374")
      : ("linux/lib", "liboo2corelinux64.so.9", "ed7e98f70be1254a80644efd3ae442ff61f854a2fe9debb0b978b95289884e9c");
    Directory.CreateDirectory(cacheDir);
    var file = Path.Combine(cacheDir, name);
    static string Sha(byte[] b) => Convert.ToHexString(SHA256.HashData(b)).ToLowerInvariant();
    if (File.Exists(file) && Sha(File.ReadAllBytes(file)) == sha) return file;
    using var http = new HttpClient { Timeout = TimeSpan.FromMinutes(2) };
    var bytes = http.GetByteArrayAsync(OodleUrl + path + "/" + name).GetAwaiter().GetResult();
    if (Sha(bytes) != sha) throw new InvalidDataException($"downloaded {name} does not match its expected SHA-256");
    File.WriteAllBytes(file, bytes);
    return file;
  }
}

/// Extraction of the new content layout (build 27085696 on: everything under DwarvenRealms/, stat code moved to
/// C++, so no blueprint bytecode is exported): data FORMAT 4, read by dr-core's v2 engine. Tables keep their
/// Content-relative path and CUE4Parse's references as they are; readers find a table by its asset name.
static class GameExport4 {
  const string Content = "ProjectAlpha/Content/";
  /// Version of this layout's extracted data (dr_core::setup::DATA_FORMAT_V2).
  const int Format = 4;
  // Data assets (DA_*) the planner may read: tree layouts, UI style, pacing. The others (VFX) are not game data.
  static readonly string[] DataAssetFolders = ["DwarvenRealms/Data/", "DwarvenRealms/UI/", "DwarvenRealms/Abilities/", "DwarvenRealms/Items/"];
  static readonly string[] Configs = ["DefaultBalance.ini", "DefaultGame.ini"];
  // Tables the v2 engine cannot work without: the extraction fails when one cannot be read.
  static readonly string[] Essential = [
    "DT_Items", "DT_Base_Item_Attributes", "DT_Attributes", "DT_EquipmentAffixes", "DT_Equipment_Modifiers", "DT_Runes",
    "DT_PlayerAbilities", "DT_WeaponAttacks", "DT_SubclassTrees", "DT_GENERATED_SkillTree_Main", "DA_SkillTree",
    "DT_ElvenTreeNodes", "DT_StatusEffects", "DT_PlayerRaces", "BP_Character_Player",
  ];
  // Tables (by asset name) whose icons the planner shows: items, attributes, tree/oath/elven nodes, sigils, attacks,
  // runes, cards, status effects, races, stations. Every DT_Skills_* (stance skills) too.
  static readonly string[] IconTables = [
    "DT_Items", "DT_Base_Item_Attributes", "DT_Attributes", "DT_Equipment_Modifiers", "DT_Runes", "DT_Oathwords", "DT_ForgePatterns",
    "DT_PlayerAbilities", "DT_WeaponAttacks", "DT_AttackCards", "DT_SubclassTrees", "DT_StanceExtendedDescriptions",
    "DT_GENERATED_SkillTree_Main", "DA_SkillTree", "DT_ElvenTreeNodes", "DA_ElvenTree", "DT_StatusEffects", "DT_RuptureCards",
    "DT_RuptureFortunes", "DT_PlayerRaces", "DT_HomeFort_StationsUpgrades",
  ];
  // Whole texture folders: UI chrome (frames, slot silhouettes, oath backgrounds), stat, oath and rune icons, the
  // skill tree's own textures (root node, cooldown/damage badges) and item modifier frames.
  static readonly string[] TextureFolders = [
    "DwarvenRealms/UI/Textures/UI/", "DwarvenRealms/UI/Textures/Frames/", "DwarvenRealms/UI/Textures/Base/", "DwarvenRealms/UI/Textures/Fill/",
    "DwarvenRealms/UI/Textures/HUD/", "DwarvenRealms/UI/Textures/Subclass/", "DwarvenRealms/UI/Icons/newstatsicons/", "DwarvenRealms/UI/Icons/Oaths/",
    "DwarvenRealms/UI/Icons/Runes/", "DwarvenRealms/UI/SkillTree_S3/", "DwarvenRealms/Items/EquipmentModifiers/",
  ];
  static readonly string[] Textures = ["DwarvenRealms/UI/Icons/New_Icons/dwarven-heart"];
  const string FontFolder = "DwarvenRealms/UI/Fonts/";
  // Blueprints whose class defaults the v2 engine reads (base stats, basic attack animations, components): the ones
  // FORMAT 3 exported that still exist, now mostly without bytecode. Exported with the tables.
  static readonly string[] Blueprints = [
    "BP_Character_Player", "BP_PlayerManagerComponent", "BP_GameLibrary", "BP_PlayerStanceSkillManagerComponent", "BP_RaceManager",
    "BP_PetManager", "BP_ContainerComponent", "BP_EquipmentComponent", "BP_HotbarComponent", "BP_PlayerController",
    "BP_PotionManager", "BP_RuptureOrbsComponent", "BP_ElvenSkillTree_Harp",
  ];

  static string Rel(string k) => k[Content.Length..];
  static bool Under(string k, string[] folders) => folders.Any(f => Rel(k).StartsWith(f, StringComparison.OrdinalIgnoreCase));

  /// `partial` (developer mode, mappings older than the game build): tables that cannot be read are listed in
  /// data/extracted/UNREADABLE instead of failing the extraction.
  public static int Run(DefaultFileProvider provider, List<string> keys, string extracted, string assets, bool partial) {
    var tablesDir = Path.Combine(extracted, "tables");
    var tables = keys.Where(IsTable).ToList();
    // Asset name -> exported file. When two assets share a name, the one under DwarvenRealms/ wins.
    var byName = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
    var unreadable = new List<string>();
    GameExport.Each(tables, "tables", k => {
      var name = Path.GetFileNameWithoutExtension(k);
      object obj;
      if (k.EndsWith(".locres")) obj = new FTextLocalizationResource(new FByteArchive(k, provider.Files[k].Read()));
      else {
        var exports = provider.LoadPackage(k).GetExports().ToList();
        // A table whose row struct changed since the mappings were dumped reads as no rows, without an error.
        var size = provider.Files.TryGetValue(Path.ChangeExtension(k, ".uexp"), out var uexp) ? uexp.Size : 0;
        if (exports.OfType<UDataTable>().Any(t => t.RowMap.Count == 0) && size > 128) {
          unreadable.Add(name);
          throw new InvalidDataException($"no row could be read from {name} ({size} bytes): its row struct is not the one in the mappings");
        }
        obj = exports;
      }
      var p = Path.Combine(tablesDir, Rel(k).Replace(".uasset", ".json").Replace(".locres", ".locres.json"));
      Directory.CreateDirectory(Path.GetDirectoryName(p));
      File.WriteAllText(p, JsonConvert.SerializeObject(obj, Formatting.Indented));
      if (!byName.ContainsKey(name) || Rel(k).StartsWith("DwarvenRealms/")) byName[name] = p;
    });
    var missing = Essential.Where(t => unreadable.Contains(t) || !byName.ContainsKey(t)).ToList();
    if (partial && unreadable.Count > 0) File.WriteAllLines(Path.Combine(extracted, "UNREADABLE"), unreadable.Order(StringComparer.Ordinal));
    if (missing.Count > 0 && !partial)
      throw new InvalidDataException($"cannot read {string.Join(", ", missing)}: the mappings (.usmap) do not match this game build, dump them again");
    JArray Load(string name) => byName.TryGetValue(name, out var p) ? JArray.Parse(File.ReadAllText(p)) : null;
    JObject Rows(string name) => GameExport.At(Load(name)?.FirstOrDefault(), "Rows") as JObject ?? [];

    GameExport.Step("config");
    foreach (var c in Configs) {
      if (provider.Files.TryGetValue("ProjectAlpha/Config/" + c, out var file)) {
        Directory.CreateDirectory(Path.Combine(extracted, "config"));
        File.WriteAllBytes(Path.Combine(extracted, "config", c), file.Read());
      } else GameExport.Warn($"config not found: ProjectAlpha/Config/{c}");
    }

    GameExport.Step("animations");
    // Weapon skills (DT_WeaponAttacks), the first basic attack of each weapon (BP_Character_Player's defaults), the
    // basic-attack combo folders, and every animation a combo continues into.
    var montages = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
    var cdo = Load("BP_Character_Player")?.OfType<JObject>().FirstOrDefault(e => e["Name"]?.ToString().StartsWith("Default__") == true);
    var firstAttacks = (cdo?["Properties"] as JObject ?? []).Properties().Where(p => p.Name.Contains("Attack") || p.Name.Contains("Shoot")).Select(p => p.Value);
    foreach (var r in AnimRefs(Load("DT_WeaponAttacks")).Concat(AnimRefs(new JArray(firstAttacks))))
      if (Key(r) is string k && provider.Files.ContainsKey(k)) montages.Add(k);
    var animKeys = keys.Where(k => montages.Contains(k) || (k.EndsWith(".uasset") && Under(k, GameExport.AnimFolders))).ToList();
    // Keys as dr-core looks them up: a table's ObjectPath without its export index (`ProjectAlpha/Content/A/B`), the
    // same rule as FORMAT 3, whose tables wrote these references as `/Game/A/B`. "next" follows it.
    string AnimKey(string k) => Path.ChangeExtension(k, null);
    var anims = new SortedDictionary<string, JObject>(StringComparer.Ordinal);
    while (animKeys.Count > 0) {
      GameExport.Each(animKeys, "animations", k => {
        if (GameExport.AnimEntry(GameExport.Exports(provider, k)) is not JObject entry) return;
        if (entry["next"]?.ToString() is string next) entry["next"] = AnimKey(Key(next));
        anims[AnimKey(k)] = entry;
      });
      animKeys = anims.Values.Select(e => e["next"]?.ToString()).Where(n => n != null && !anims.ContainsKey(n) && provider.Files.ContainsKey(n + ".uasset"))
        .Select(n => n + ".uasset").Distinct().ToList();
    }
    GameExport.Write(Path.Combine(extracted, "attack_anims.json"), new JObject(anims.Select(kv => new JProperty(kv.Key, kv.Value))));

    GameExport.Step("skill_tree");
    var skillTree = Load("DA_SkillTree")?.FirstOrDefault() as JObject ?? throw new InvalidDataException("DA_SkillTree not found");
    GameExport.Write(Path.Combine(extracted, "skill_tree.json"), TreeLayout(skillTree, Rows("DT_GENERATED_SkillTree_Main")));
    GameExport.Step("elven_tree");
    // DA_ElvenTree only has a layout when it is a tree (DRTreeData, like DA_SkillTree).
    if (Load("DA_ElvenTree")?.FirstOrDefault() is JObject elven && GameExport.At(elven, "Properties", "Nodes") is JArray)
      GameExport.Write(Path.Combine(extracted, "elven_tree.json"), TreeLayout(elven, Rows("DT_ElvenTreeNodes")));
    else GameExport.Warn("DA_ElvenTree has no tree layout: elven_tree.json not written");

    var wanted = new SortedSet<string>(StringComparer.Ordinal);
    foreach (var t in byName.Keys.Where(n => IconTables.Contains(n, StringComparer.OrdinalIgnoreCase) || n.StartsWith("DT_Skills_", StringComparison.OrdinalIgnoreCase)).ToList())
      foreach (var path in IconRefs(Load(t))) if (Key(path) is string k && provider.Files.ContainsKey(k)) wanted.Add(k);
    foreach (var t in Textures) if (Key("/Game/" + t) is string k && provider.Files.ContainsKey(k)) wanted.Add(k);
    // Not code, tables, materials or widgets: what is left in the folders is textures.
    string[] skip = ["BP_", "WBP_", "UI_", "DT_", "DA_", "ST_", "M_", "MI_", "MF_", "E_", "STR_", "F_"];
    foreach (var k in keys)
      if (k.EndsWith(".uasset") && Under(k, TextureFolders) && !skip.Any(s => Path.GetFileName(k).StartsWith(s))) wanted.Add(k);
    GameExport.ExportTextures(provider, [.. wanted], assets, Rel);

    GameExport.Step("fonts");
    Directory.CreateDirectory(Path.Combine(assets, "fonts"));
    foreach (var k in keys.Where(k => k.EndsWith(".ufont") && Under(k, [FontFolder])))
      File.WriteAllBytes(Path.Combine(assets, "fonts", Path.GetFileNameWithoutExtension(k) + ".ttf"), provider.Files[k].Read());
    return Format;
  }

  static bool IsTable(string k) {
    var rel = Rel(k);
    var name = Path.GetFileName(k);
    if (rel.StartsWith("Localization/", StringComparison.OrdinalIgnoreCase)) return name.Equals("Game.locres", StringComparison.OrdinalIgnoreCase);
    if (!k.EndsWith(".uasset")) return false;
    if (rel.StartsWith("LocalizationSource/", StringComparison.OrdinalIgnoreCase)) return true;
    return name.StartsWith("DT_") || name.StartsWith("ST_") || (name.StartsWith("DA_") && Under(k, DataAssetFolders))
      || Blueprints.Contains(Path.GetFileNameWithoutExtension(k));
  }

  /// Animation references of an exported asset: `{ObjectName: "AnimSequence'...'" or "AnimMontage'...'", ObjectPath}`.
  static IEnumerable<string> AnimRefs(JToken t) {
    if (t is JArray arr) {
      foreach (var v in arr) foreach (var r in AnimRefs(v)) yield return r;
    } else if (t is JObject o) {
      if (o["ObjectName"]?.ToString() is string n && (n.StartsWith("AnimSequence'") || n.StartsWith("AnimMontage'")) && o["ObjectPath"]?.ToString() is string p)
        yield return p;
      foreach (var v in o.Properties()) foreach (var r in AnimRefs(v.Value)) yield return r;
    }
  }

  /// Pak key of a reference: `/Game/A/B.B` (or a soft `/Game/A/B.B` path), or `ProjectAlpha/Content/A/B.0`.
  static string Key(string reference) {
    if (string.IsNullOrEmpty(reference) || reference == "None") return null;
    var path = reference.Split('.')[0];
    var rest = path.StartsWith("/Game/") ? path["/Game/".Length..] : path.StartsWith(Content) ? path[Content.Length..] : null;
    return rest == null ? null : Content + rest + ".uasset";
  }

  /// `data/assets` file of a texture reference (`A/B.webp`), as dr-core's asset paths.
  static JToken AssetPath(JToken reference) {
    var r = reference as JObject;
    var key = Key(r?["AssetPathName"]?.ToString() ?? r?["ObjectPath"]?.ToString());
    return Str(key == null ? null : Path.ChangeExtension(Rel(key), ".webp"));
  }

  /// Texture references of an exported table: values of the properties named *Icon* or Background (a hard
  /// reference `{ObjectName, ObjectPath}`, a soft one `{AssetPathName}`, or an array of them).
  static IEnumerable<string> IconRefs(JToken t) {
    if (t is JArray arr) {
      foreach (var v in arr) foreach (var r in IconRefs(v)) yield return r;
    } else if (t is JObject o) {
      foreach (var p in o.Properties()) {
        if (p.Name.Contains("Icon") || p.Name == "Background")
          foreach (var v in p.Value is JArray a ? a.ToArray() : new[] { p.Value })
            if (v is JObject r && (r["AssetPathName"] ?? r["ObjectPath"])?.ToString() is string s && s.Length > 0) yield return s;
        foreach (var r in IconRefs(p.Value)) yield return r;
      }
    }
  }

  static JToken Str(string s) => s == null ? JValue.CreateNull() : new JValue(s);

  static string EnumValue(JToken t) {
    var s = t?.ToString();
    return string.IsNullOrEmpty(s) || s == "None" ? null : s.Split("::")[^1];
  }

  /// A tree layout (DRTreeData: Nodes, Links, CanvasSize, Start, Zoom*). Positions are the top-left corners of the
  /// nodes on the canvas. A node's row is its ID when the table has it; a choice node's options are the rows
  /// `<ID>_<i>` with OptionIcons[i]. Links refer to the nodes by ID.
  static JObject TreeLayout(JObject asset, JObject rows) {
    var p = asset["Properties"] as JObject ?? [];
    var nodes = p["Nodes"] as JArray ?? [];
    if (nodes.Count == 0) throw new InvalidDataException($"no node in {asset["Name"]}");
    var ids = nodes.Select(n => n["ID"]?.ToString()).ToList();
    JToken Row(string name) => Str(rows.ContainsKey(name) ? name : null);
    var outNodes = new JArray();
    foreach (var n in nodes.OfType<JObject>()) {
      var id = n["ID"]?.ToString() ?? "";
      var optionIcons = n["OptionIcons"] as JArray ?? [];
      // Option rows: `<ID>_0`, `<ID>_1`... (main tree), else `<ID>_<Name>` in table order (elven vows).
      var optionRows = new List<string>();
      if (rows.ContainsKey($"{id}_0")) for (int i = 0; rows.ContainsKey($"{id}_{i}"); i++) optionRows.Add($"{id}_{i}");
      else if (optionIcons.Count > 0)
        optionRows.AddRange(rows.Properties().Select(r => r.Name).Where(r => r.StartsWith(id + "_") && !r[(id.Length + 1)..].Contains('_') && !ids.Contains(r)));
      var options = new JArray();
      for (int i = 0; i < Math.Max(optionIcons.Count, optionRows.Count); i++)
        options.Add(new JObject {
          ["row"] = Str(i < optionRows.Count ? optionRows[i] : null),
          ["icon"] = i < optionIcons.Count ? AssetPath(optionIcons[i]) : JValue.CreateNull(),
        });
      var node = new JObject {
        ["id"] = id,
        ["row"] = Row(id),
        ["kind"] = Str(EnumValue(n["Kind"])?.ToLowerInvariant()),
        ["x"] = GameExport.At(n, "Pos", "X"),
        ["y"] = GameExport.At(n, "Pos", "Y"),
        ["w"] = GameExport.At(n, "Size", "X"),
        ["h"] = GameExport.At(n, "Size", "Y"),
        ["icon"] = AssetPath(n["Icon"]),
        ["options"] = options,
      };
      // Outer (endless) branches: their tier, the large node they hang from, and their place along the branch.
      foreach (var (from, to) in new[] { ("Tier", "tier"), ("Anchor", "anchor"), ("Branch", "branch") })
        node[to] = Str(EnumValue(n[from]));
      node["step"] = n["Step"] ?? new JValue(0);
      // Fields this version does not know yet are kept as they are.
      string[] known = ["ID", "Kind", "Pos", "Size", "Icon", "OptionIcons", "Tier", "Anchor", "Branch", "Step"];
      foreach (var extra in n.Properties().Where(x => !known.Contains(x.Name))) node["extra_" + extra.Name] = extra.Value;
      outNodes.Add(node);
    }
    var links = new JArray();
    foreach (var l in (p["Links"] as JArray ?? []).OfType<JObject>()) {
      int a = l["A"]?.Value<int>() ?? -1, b = l["B"]?.Value<int>() ?? -1;
      if (a >= 0 && a < ids.Count && b >= 0 && b < ids.Count) links.Add(new JArray(ids[a], ids[b]));
      else GameExport.Warn($"{asset["Name"]}: link {a}-{b} out of range");
    }
    return new JObject {
      ["canvas"] = new JArray(GameExport.At(p, "CanvasSize", "X"), GameExport.At(p, "CanvasSize", "Y")),
      ["start"] = p["Start"],
      ["zoom"] = new JObject { ["min"] = p["ZoomMin"], ["max"] = p["ZoomMax"], ["default"] = p["ZoomDefault"], ["step"] = p["ZoomStep"] },
      ["nodes"] = outNodes,
      ["links"] = links,
    };
  }
}

/// The mappings dumper: RE-UE4SS plus the DRDump mod (tools/extract/ue4ss-dump/DRDump), in the game's Win64 folder.
/// Only what it installed is removed: the list is kept in dr-planner-ue4ss.json next to the game executable.
static class Dumper {
  const string Release = "https://api.github.com/repos/UE4SS-RE/RE-UE4SS/releases/tags/experimental-latest";
  const string ManifestName = "dr-planner-ue4ss.json";

  static void Emit(JObject o) { Console.Out.WriteLine(o.ToString(Formatting.None)); Console.Out.Flush(); }

  public static int Run(string[] a) {
    try {
      if (a.Length < 2) throw new ArgumentException("usage: dr-extract dumper install|remove|status <gameDir>");
      var win64 = Path.Combine(a[1], "ProjectAlpha", "Binaries", "Win64");
      if (!Directory.Exists(win64)) throw new DirectoryNotFoundException($"no ProjectAlpha/Binaries/Win64 folder in {a[1]}");
      var manifest = Path.Combine(win64, ManifestName);
      switch (a[0]) {
        case "status":
          Emit(new JObject { ["installed"] = File.Exists(manifest), ["running"] = GameRunning() });
          return 0;
        case "install":
          Install(win64, manifest);
          return 0;
        case "remove":
          Remove(win64, manifest);
          return 0;
        default:
          throw new ArgumentException($"unknown dumper command {a[0]}");
      }
    } catch (Exception e) {
      Emit(new JObject { ["error"] = e.Message });
      return 1;
    }
  }

  /// The game process (Windows, or Wine/Proton where the process name is cut to 15 characters).
  static bool GameRunning() =>
    System.Diagnostics.Process.GetProcesses().Any(p => { try { return p.ProcessName.StartsWith("ProjectAlpha-Wi", StringComparison.OrdinalIgnoreCase); } catch { return false; } });

  static void Install(string win64, string manifest) {
    if (GameRunning()) throw new InvalidOperationException("the game is running: close it first");
    if (!File.Exists(manifest) && (File.Exists(Path.Combine(win64, "dwmapi.dll")) || Directory.Exists(Path.Combine(win64, "ue4ss"))))
      throw new InvalidOperationException("UE4SS is already installed in this game folder: add the DRDump mod to it by hand (see the README)");

    Emit(new JObject { ["step"] = "download" });
    using var http = new HttpClient { Timeout = TimeSpan.FromMinutes(5) };
    http.DefaultRequestHeaders.UserAgent.ParseAdd("dr-planner");
    var release = JObject.Parse(http.GetStringAsync(Release).GetAwaiter().GetResult());
    var asset = (release["assets"] as JArray ?? []).OfType<JObject>()
      .FirstOrDefault(x => x["name"]?.ToString() is string n && n.StartsWith("UE4SS_v") && n.EndsWith(".zip"))
      ?? throw new InvalidDataException("no UE4SS_v*.zip in the latest RE-UE4SS experimental release");
    var bytes = http.GetByteArrayAsync(asset["browser_download_url"].ToString()).GetAwaiter().GetResult();
    var digest = asset["digest"]?.ToString();
    if (digest != null && digest.StartsWith("sha256:")) {
      var sha = Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant();
      if (sha != digest["sha256:".Length..]) throw new InvalidDataException($"{asset["name"]} does not match its SHA-256");
    }

    Emit(new JObject { ["step"] = "install" });
    // A reinstall keeps the list of the first install (those files exist now, but are still ours).
    var created = File.Exists(manifest)
      ? (JObject.Parse(File.ReadAllText(manifest))["files"] as JArray ?? []).Select(f => f.ToString()).ToList()
      : new List<string>();
    using (var zip = new System.IO.Compression.ZipArchive(new MemoryStream(bytes))) {
      foreach (var top in zip.Entries.Select(e => e.FullName.Split('/')[0]).Distinct())
        if (!created.Contains(top) && !File.Exists(Path.Combine(win64, top)) && !Directory.Exists(Path.Combine(win64, top))) created.Add(top);
      var root = Path.GetFullPath(win64) + Path.DirectorySeparatorChar;
      foreach (var e in zip.Entries) {
        var dst = Path.GetFullPath(Path.Combine(win64, e.FullName));
        if (!dst.StartsWith(root, StringComparison.Ordinal)) throw new InvalidDataException($"unsafe path in the archive: {e.FullName}");
        if (e.FullName.EndsWith('/')) { Directory.CreateDirectory(dst); continue; }
        Directory.CreateDirectory(Path.GetDirectoryName(dst));
        System.IO.Compression.ZipFileExtensions.ExtractToFile(e, dst, true);
      }
    }
    var mods = Path.Combine(win64, "ue4ss", "Mods");
    var script = Path.Combine(mods, "DRDump", "Scripts", "main.lua");
    Directory.CreateDirectory(Path.GetDirectoryName(script));
    using (var src = typeof(Dumper).Assembly.GetManifestResourceStream("DRDump.main.lua") ?? throw new InvalidDataException("DRDump mod missing from dr-extract"))
    using (var dst = File.Create(script)) src.CopyTo(dst);
    // Only the dumper (and UE4SS's own keybinds): the other sample mods are not needed.
    File.WriteAllText(Path.Combine(mods, "mods.txt"), "Keybinds : 1\nDRDump : 1\n");
    File.WriteAllText(manifest, new JObject { ["files"] = new JArray(created), ["release"] = asset["name"] }.ToString());
    Emit(new JObject { ["step"] = "done", ["release"] = asset["name"] });
  }

  static void Remove(string win64, string manifest) {
    if (!File.Exists(manifest)) throw new InvalidOperationException("the planner did not install UE4SS in this game folder");
    if (GameRunning()) throw new InvalidOperationException("the game is running: close it first");
    var files = (JObject.Parse(File.ReadAllText(manifest))["files"] as JArray ?? []).Select(f => f.ToString());
    foreach (var f in files) {
      if (f.Contains("..") || f.Contains('/') || f.Contains('\\') || f.Length == 0) continue;
      var p = Path.Combine(win64, f);
      if (Directory.Exists(p)) Directory.Delete(p, true);
      else if (File.Exists(p)) File.Delete(p);
    }
    File.Delete(manifest);
    Emit(new JObject { ["step"] = "done" });
  }
}
