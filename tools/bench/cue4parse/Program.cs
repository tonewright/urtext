// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// The bench's work done by CUE4Parse, over the packages the bench listed: the same files, threads, passes and digests.

using System.Buffers.Binary;
using System.Diagnostics;
using System.IO.Hashing;
using System.Text.RegularExpressions;
using CUE4Parse.Encryption.Aes;
using CUE4Parse.FileProvider;
using CUE4Parse.UE4.Assets;
using CUE4Parse.UE4.Assets.Exports.Texture;
using CUE4Parse.UE4.Objects.Core.Misc;
using CUE4Parse.UE4.Objects.UObject;
using CUE4Parse.UE4.Versions;

const string Usage = "usage: bench open|extract|textures|digest --game <an EGame of CUE4Parse's> --keys <file> --list <file> [--threads <n>] [--passes <n>] <folder of paks>...";

Serilog.Log.Logger = new Serilog.LoggerConfiguration().CreateLogger();
if (args.Length == 0) { Console.Error.WriteLine(Usage); return 2; }
var (options, folders) = (new Dictionary<string, string>(), new List<string>());
for (var i = 1; i < args.Length; i++) if (args[i].StartsWith("--")) options[args[i]] = args[++i]; else folders.Add(args[i]);
var (work, threads, passes) = (args[0], int.Parse(options.GetValueOrDefault("--threads", "1")), int.Parse(options.GetValueOrDefault("--passes", "5")));
var game = Enum.Parse<EGame>(options["--game"]);
var keys = Regex.Matches(File.ReadAllText(options["--keys"]), "(?<![0-9a-fA-F])[0-9a-fA-F]{64}(?![0-9a-fA-F])").Select(key => new FAesKey("0x" + key.Value)).ToArray();

var from = Stopwatch.StartNew();
if (work == "open") {
    var opened = new List<double>();
    var held = "";
    for (var pass = 0; pass < passes; pass++) {
        from.Restart();
        var paks = Open();
        opened.Add(from.Elapsed.TotalMilliseconds);
        held = $"{paks.Files.Count} files, {paks.UnloadedVfs.Count} paks not opened";
        paks.Dispose();
        GC.Collect();
    }
    Told("open", opened, held);
    return 0;
}

var provider = Open();
var stems = File.ReadAllLines(options["--list"]);
var files = stems.SelectMany(stem => new[] { ".uasset", ".uexp", ".ubulk" }.Select(end => stem + end)).Where(provider.Files.ContainsKey).ToArray();
if (work == "digest") {
    var (whole, read) = (new Crc32(), 0);
    foreach (var file in files) if (Extracted(file) is { } bytes) { Append(whole, bytes); read++; }
    Console.WriteLine($"extract digest {whole.GetCurrentHashAsUInt32():x8} over {read} of {files.Length} files");
    var (levels, textures) = (0, 0);
    whole.Reset();
    foreach (var stem in stems) if (Texture(stem, level => { Append(whole, level); levels++; })) textures++;
    Console.WriteLine($"texture digest {whole.GetCurrentHashAsUInt32():x8} over {textures} textures, {levels} levels");
    return 0;
}

var times = new List<double>();
var told = "";
for (var pass = 0; pass < passes; pass++) {
    long bytes = 0;
    var count = 0;
    from.Restart();
    if (work == "textures") Each(stems, stem => {
        long size = 0;
        if (!Texture(stem, level => size += level.Length)) return;
        Interlocked.Add(ref bytes, size);
        Interlocked.Increment(ref count);
    });
    else Each(files, file => {
        if (Extracted(file) is not { } made) return;
        Interlocked.Add(ref bytes, made.Length);
        Interlocked.Increment(ref count);
    });
    times.Add(from.Elapsed.TotalMilliseconds);
    told = $"{count} read, {bytes / 1e6:F1} MB";
}
Told(work, times, told);
return 0;

DefaultFileProvider Open() {
    var paks = new DefaultFileProvider(new DirectoryInfo(folders[0]), folders.Skip(1).Select(folder => new DirectoryInfo(folder)).ToArray(), SearchOption.TopDirectoryOnly, new VersionContainer(game), StringComparer.Ordinal);
    paks.Initialize();
    paks.Mount();
    var fitting = new Dictionary<FGuid, FAesKey>();
    foreach (var pak in paks.UnloadedVfs) if (!fitting.ContainsKey(pak.EncryptionKeyGuid) && keys.FirstOrDefault(pak.TestAesKey) is { } key) fitting[pak.EncryptionKeyGuid] = key;
    paks.SubmitKeys(fitting);
    return paks;
}

byte[] Extracted(string file) {
    try { return provider.SaveAsset(file); } catch { return null; }
}

bool Texture(string stem, Action<byte[]> level) {
    IPackage package;
    try { package = provider.LoadPackage(stem + ".uasset"); } catch { return false; }
    for (var n = 0; n < package.ExportMapLength; n++) {
        if (package.ResolvePackageIndex(new FPackageIndex(package, n + 1)) is not { } export || export.Class?.Name.Text != "Texture2D" || export.Name.Text.StartsWith("Default__")) continue;
        if (export.Load() is not UTexture2D texture) return false;
        for (var mip = 0; mip < texture.PlatformData.Mips.Length; mip++) if (texture.GetMip(mip) is { } made) level(made.BulkData.Data);
        return true;
    }
    return false;
}

void Each(string[] items, Action<string> does) {
    var next = -1;
    var working = Enumerable.Range(0, threads).Select(_ => new Thread(() => { int n; while ((n = Interlocked.Increment(ref next)) < items.Length) does(items[n]); }, 16 << 20)).ToArray();
    foreach (var thread in working) thread.Start();
    foreach (var thread in working) thread.Join();
}

void Append(Crc32 whole, byte[] bytes) {
    Span<byte> word = stackalloc byte[4];
    BinaryPrimitives.WriteUInt32LittleEndian(word, Crc32.HashToUInt32(bytes));
    whole.Append(word);
}

void Told(string what, List<double> took, string held) {
    var sorted = took.Order().ToArray();
    var threaded = what == "open" ? Environment.ProcessorCount : threads;
    Console.WriteLine($"{what}, {threaded} threads: median {sorted[sorted.Length / 2]:F1} ms, first {took[0]:F1}, least {sorted[0]:F1}, most {sorted[^1]:F1}; {held}; peak {Process.GetCurrentProcess().PeakWorkingSet64 / 1000000} MB");
}
