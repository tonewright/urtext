// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// The bench's work on a Unity game done by AnimeStudio, over the files the bench listed: the same assets, threads, passes and
// digests.

using System.Buffers.Binary;
using System.Diagnostics;
using System.IO.Hashing;
using System.Runtime.InteropServices;
using System.Text;
using AnimeStudio;
using Texture2DDecoder;

const string Usage = "usage: bench materials|meshes|textures|animations|digest --game <a game of AnimeStudio's> --list <file> [--threads <n>] [--passes <n>]";

if (args.Length == 0) { Console.Error.WriteLine(Usage); return 2; }
var options = new Dictionary<string, string>();
for (var i = 1; i < args.Length; i += 2) options[args[i]] = args[i + 1];
var (work, threads, passes) = (args[0], int.Parse(options.GetValueOrDefault("--threads", "1")), int.Parse(options.GetValueOrDefault("--passes", "5")));
var game = GameManager.GetGame(options["--game"]);
var files = File.ReadAllLines(options["--list"]);
var classes = new Dictionary<string, ClassIDType> { ["materials"] = ClassIDType.Material, ["meshes"] = ClassIDType.Mesh, ["textures"] = ClassIDType.Texture2D, ["animations"] = ClassIDType.AnimationClip };
// Its later decoder of ACL, the default, crashes on the clips of this game.
USE_ZZZ_ACL_V2.enabled = false;
Logger.Silent = true;
Progress.Silent = true;

foreach (var (name, wanted) in classes) {
    if (work != name && work != "digest") continue;
    // It lists every object, and reads those of this class alone.
    TypeFlags.SetTypes(new() { [wanted] = (true, true) });
    var (times, told) = (new List<double>(), "");
    for (var pass = 0; pass < (work == "digest" ? 1 : passes); pass++) {
        var (read, refused, size, digest) = (0, 0, 0L, 0L);
        var from = Stopwatch.StartNew();
        Each(files, file => {
            var manager = new AssetsManager { Game = game, ResolveDependencies = false };
            // With `true` it would look through the game's folder for the parts of split files, and write them there as one.
            // Its last step ties models to their parts, which are not read, and gives up. The objects are loaded by then.
            try { manager.LoadFiles([file], false); } catch (Exception why) when (why.Message.StartsWith("Invalid PPtr")) { }
            var loaded = manager.assetsFileList.SelectMany(held => held.Objects).Where(asset => asset.type == wanted).ToArray();
            // It passes over an object that it cannot load, and says so only in its log.
            Interlocked.Add(ref refused, manager.assetsFileList.Sum(held => held.m_Objects.Count(listed => listed.classID == (int)wanted)) - loaded.Length);
            foreach (var asset in loaded) {
                var whole = work == "digest" ? new Crc32() : null;
                var held = 0L;
                try {
                    Read(asset, bytes => { held += bytes.Length; whole?.Append(bytes); });
                    Interlocked.Increment(ref read);
                } catch { Interlocked.Increment(ref refused); }
                Interlocked.Add(ref size, held);
                if (whole != null) Interlocked.Add(ref digest, whole.GetCurrentHashAsUInt32());
            }
            manager.Clear();
        });
        times.Add(from.Elapsed.TotalMilliseconds);
        told = work == "digest" ? $"{name} digest {digest:x16} over {read}, {refused} not read" : $"{read} read, {refused} not, {size / 1e6:F1} MB";
    }
    if (work == "digest") Console.WriteLine(told); else Told(name, times, told);
}
return 0;

// It decodes a mesh or a material as it loads it, so only the pixels of a texture and the samples of an animation are left to read.
void Read(AnimeStudio.Object asset, Take take) {
    switch (asset) {
        case Texture2D texture:
            var bytes = texture.image_data.GetData();
            take(texture.m_TextureFormat is TextureFormat.DXT1Crunched or TextureFormat.DXT5Crunched && bytes.Length > 0 ? TextureDecoder.UnpackUnityCrunch(bytes) : bytes);
            break;
        case Mesh mesh:
            take(MemoryMarshal.AsBytes(mesh.m_Vertices.AsSpan(0, mesh.m_VertexCount * 3)));
            take(MemoryMarshal.AsBytes(CollectionsMarshal.AsSpan(mesh.m_Indices)));
            break;
        case AnimationClip clip:
            // Of a legacy clip and the streamed, dense and constant curves it has decoded the keys, but plays none.
            var packed = clip.m_MuscleClip?.m_Clip?.m_ACLClip;
            if (packed is not { IsSet: true }) break;
            packed.Process(game, out var values, out var times);
            // It decodes a sample past the end. What it does not find in the clip it leaves out, so only the first sample of a
            // clip with samples in another file is as it should be.
            var samples = clip.m_StreamData is { size: > 0 } ? 1 : (int)MathF.Round(clip.m_MuscleClip.m_StopTime * clip.m_SampleRate) + 1;
            // It has the numbers of the transforms first, and of the curves after them only those that ACL itself lays out.
            var (width, bound) = (values.Length / times.Length, clip.m_ClipBindingConstant.genericBindings);
            var transforms = bound.TakeWhile(to => to.typeID == ClassIDType.Transform && to.attribute is >= 1 and <= 3).Sum(to => to.attribute == 2 ? 4 : 3);
            for (var n = 0; n < Math.Min(samples, times.Length); n++) take(MemoryMarshal.AsBytes(values.AsSpan(n * width, Math.Min(width, transforms))));
            break;
        case Material material:
            var saved = material.m_SavedProperties;
            foreach (var (name, held) in saved.m_TexEnvs) Named(take, name, held.m_Scale.X, held.m_Scale.Y, held.m_Offset.X, held.m_Offset.Y);
            foreach (var (name, number) in saved.m_Floats) Named(take, name, number);
            foreach (var (name, colour) in saved.m_Colors) Named(take, name, colour.R, colour.G, colour.B, colour.A);
            Span<byte> id = stackalloc byte[8];
            foreach (var (_, held) in saved.m_TexEnvs) { BinaryPrimitives.WriteInt64LittleEndian(id, held.m_Texture.m_PathID); take(id); }
            break;
    }
}

static void Named(Take take, string name, params ReadOnlySpan<float> numbers) {
    take(Encoding.UTF8.GetBytes(name));
    take(MemoryMarshal.AsBytes(numbers));
}

void Each(string[] items, Action<string> does) {
    var next = -1;
    var working = Enumerable.Range(0, threads).Select(_ => new Thread(() => { int n; while ((n = Interlocked.Increment(ref next)) < items.Length) does(items[n]); }, 16 << 20)).ToArray();
    foreach (var thread in working) thread.Start();
    foreach (var thread in working) thread.Join();
}

void Told(string what, List<double> took, string held) {
    var sorted = took.Order().ToArray();
    Console.WriteLine($"{what}, {threads} threads: median {sorted[sorted.Length / 2]:F1} ms, first {took[0]:F1}, least {sorted[0]:F1}, most {sorted[^1]:F1}; {held}; peak {Process.GetCurrentProcess().PeakWorkingSet64 / 1000000} MB");
}

delegate void Take(ReadOnlySpan<byte> bytes);
