# Renders Byte's 3D parts with Sculta and turns them into transparent sprites for the app.
#   powershell -ExecutionPolicy Bypass -File D:\rustiii\desktop-pet\sculpt\make-sprites.ps1
# Needs Sculta at D:\rustiii\tools\sculta\sculta.exe (override with -Sculta).
param([string]$Sculta = 'D:\rustiii\tools\sculta\sculta.exe')
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$assets = Join-Path (Split-Path $here -Parent) 'assets'
New-Item -ItemType Directory -Force $assets | Out-Null

Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

public static class SpriteCutter {
    // Removes Sculta's light studio background and its view label, keeps soft edges,
    // crops to the object and resizes so the longest side is `outSize` pixels.
    public static void Cut(string input, string output, int outSize) {
        Bitmap src;
        using (var tmp = new Bitmap(input)) { src = new Bitmap(tmp.Width, tmp.Height, PixelFormat.Format32bppArgb); using (var g = Graphics.FromImage(src)) g.DrawImage(tmp, 0, 0, tmp.Width, tmp.Height); }
        int w = src.Width, h = src.Height;
        var rect = new Rectangle(0, 0, w, h);
        var data = src.LockBits(rect, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        var px = new byte[data.Stride * h];
        Marshal.Copy(data.Scan0, px, 0, px.Length);
        int stride = data.Stride;

        // Background colour: the bottom-right corner (the top-left holds the view label).
        int bi = (h - 2) * stride + (w - 2) * 4;
        double bb = px[bi], bg = px[bi + 1], br = px[bi + 2];

        // Paint over the view label ("FRONT") in the top-left corner.
        for (int y = 0; y < Math.Min(32, h); y++) for (int x = 0; x < Math.Min(90, w); x++) {
            int i = y * stride + x * 4; px[i] = (byte)bb; px[i + 1] = (byte)bg; px[i + 2] = (byte)br;
        }

        Func<int, double> dist = i => Math.Sqrt(Sq(px[i] - bb) + Sq(px[i + 1] - bg) + Sq(px[i + 2] - br));

        // Flood-fill the background from the image border.
        var isBg = new bool[w * h];
        var q = new Queue<int>();
        for (int x = 0; x < w; x++) { q.Enqueue(x); q.Enqueue((h - 1) * w + x); }
        for (int y = 0; y < h; y++) { q.Enqueue(y * w); q.Enqueue(y * w + w - 1); }
        while (q.Count > 0) {
            int p = q.Dequeue();
            if (isBg[p]) continue;
            int x = p % w, y = p / w;
            if (dist(y * stride + x * 4) > 20) continue;
            isBg[p] = true;
            if (x > 0) q.Enqueue(p - 1); if (x < w - 1) q.Enqueue(p + 1);
            if (y > 0) q.Enqueue(p - w); if (y < h - 1) q.Enqueue(p + w);
        }

        // Alpha: 0 on the background; soft on pixels near it (anti-aliased edge); 1 inside.
        int minX = w, minY = h, maxX = 0, maxY = 0;
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
            int p = y * w + x, i = y * stride + x * 4;
            if (isBg[p]) { px[i + 3] = 0; continue; }
            bool nearBg = false;
            for (int dy = -2; dy <= 2 && !nearBg; dy++) for (int dx = -2; dx <= 2; dx++) {
                int nx = x + dx, ny = y + dy;
                if (nx >= 0 && ny >= 0 && nx < w && ny < h && isBg[ny * w + nx]) { nearBg = true; break; }
            }
            double a = 1.0;
            if (nearBg) {
                a = Math.Min(1.0, dist(i) / 90.0);
                if (a > 0.02) { // un-blend the background out of the edge colour
                    px[i]     = Clamp((px[i]     - bb * (1 - a)) / a);
                    px[i + 1] = Clamp((px[i + 1] - bg * (1 - a)) / a);
                    px[i + 2] = Clamp((px[i + 2] - br * (1 - a)) / a);
                }
            }
            px[i + 3] = (byte)Math.Round(a * 255);
            if (a > 0.02) { minX = Math.Min(minX, x); maxX = Math.Max(maxX, x); minY = Math.Min(minY, y); maxY = Math.Max(maxY, y); }
        }
        // Levels: stretch so the lit areas are near white. The app multiplies the sprite by the
        // mood colour, so a white-ish sprite keeps colours true while shadows keep the 3D shape.
        var lum = new List<double>();
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
            int i = y * stride + x * 4;
            if (px[i + 3] > 240) lum.Add(0.114 * px[i] + 0.587 * px[i + 1] + 0.299 * px[i + 2]);
        }
        if (lum.Count > 0) {
            lum.Sort();
            double p92 = lum[(int)(lum.Count * 0.92)];
            double k = Math.Min(2.0, 248.0 / Math.Max(1.0, p92));
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                int i = y * stride + x * 4;
                if (px[i + 3] == 0) continue;
                px[i] = Clamp(px[i] * k); px[i + 1] = Clamp(px[i + 1] * k); px[i + 2] = Clamp(px[i + 2] * k);
            }
        }

        Marshal.Copy(px, 0, data.Scan0, px.Length);
        src.UnlockBits(data);

        // Crop (with a little padding) and resize.
        int pad = 4;
        var crop = Rectangle.FromLTRB(Math.Max(0, minX - pad), Math.Max(0, minY - pad), Math.Min(w, maxX + pad + 1), Math.Min(h, maxY + pad + 1));
        double scale = (double)outSize / Math.Max(crop.Width, crop.Height);
        int ow = (int)Math.Round(crop.Width * scale), oh = (int)Math.Round(crop.Height * scale);
        using (var dst = new Bitmap(ow, oh, PixelFormat.Format32bppPArgb))
        using (var g = Graphics.FromImage(dst)) {
            g.Clear(Color.Transparent);
            g.CompositingMode = CompositingMode.SourceCopy;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            using (var attrs = new ImageAttributes()) {
                attrs.SetWrapMode(WrapMode.TileFlipXY); // no dark fringe at the borders
                g.DrawImage(src, new Rectangle(0, 0, ow, oh), crop.X, crop.Y, crop.Width, crop.Height, GraphicsUnit.Pixel, attrs);
            }
            dst.Save(output, ImageFormat.Png);
        }
        src.Dispose();
    }
    static double Sq(double v) { return v * v; }
    static byte Clamp(double v) { return (byte)Math.Max(0, Math.Min(255, Math.Round(v))); }
}
'@

$parts = @(
    @{ Name = 'byte-body'; Out = 'body.png'; Size = 320 },
    @{ Name = 'byte-foot'; Out = 'foot.png'; Size = 96 }
)
Push-Location $here
try {
    foreach ($p in $parts) {
        $raw = Join-Path $here "$($p.Name)-raw.png"
        & $Sculta render --view front --size 768 --aa --no-fs -o $raw "$($p.Name).sculta" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Sculta failed on $($p.Name).sculta" }
        [SpriteCutter]::Cut($raw, (Join-Path $assets $p.Out), $p.Size)
        "rendered $($p.Name).sculta -> assets\$($p.Out)"
    }
} finally { Pop-Location }
