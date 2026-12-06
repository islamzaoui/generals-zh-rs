# Generates synthetic.bik: a hand-built Bink Video v1 (BIKi) clip written for this port's
# tests. No EA footage and no Bink encoder were involved (FFmpeg ships no binkvideo encoder):
# the script emits the container (44-byte header, one silent DCT audio track at 22050 Hz mono,
# frame index with sentinel) and three intra-only all-FILL-block keyframes (16x16; luma rows
# 200/60, then 60/200, then flat 128 with neutral chroma), following the bundle/block layout of
# FFmpeg 6.1's libavcodec/bink.c and binkaudio.c. The all-zero audio packet decodes as silence.
# Regenerate with:  .\generate-synthetic.ps1 -OutPath synthetic.bik -Audio
# Verified: FFmpeg CLI decodes the video planes to exactly those values, and
# infinitier_bik_decoder decodes silent audio chunks at 22050 Hz.
param([string]$OutPath = "spike.bik", [switch]$ReverseNibbles, [switch]$Audio)
$script:bytes = [System.Collections.Generic.List[byte]]::new()
$script:acc = 0L
$script:nbits = 0
$script:totalbits = 0L
function Write-Bits([long]$v, [int]$n) {
    $script:acc = $script:acc -bor ($v -shl $script:nbits)
    $script:nbits += $n
    $script:totalbits += $n
    while ($script:nbits -ge 8) {
        $script:bytes.Add([byte]($script:acc -band 0xFF))
        $script:acc = $script:acc -shr 8
        $script:nbits -= 8
    }
}
function Align32 { while (($script:totalbits % 32) -ne 0) { Write-Bits 0 1 } }
function Rev4([int]$v) { return ((($v -band 1) -shl 3) -bor (($v -band 2) -shl 1) -bor (($v -band 4) -shr 1) -bor (($v -band 8) -shr 3)) }
function Code([int]$nib) { if ($ReverseNibbles) { return (Rev4 $nib) } else { return $nib } }
function U32([System.Collections.Generic.List[byte]]$b, [uint32]$v) { $b.AddRange([BitConverter]::GetBytes($v)) }

function Plane([int]$bw, [int]$bh, [int]$subLen, [int[]]$rowColors) {
    # bundle headers: trees all vlc_num=0 (identity)
    # 0 BLOCK_TYPES tree
    Write-Bits 0 4
    # 1 SUB_BLOCK_TYPES tree
    Write-Bits 0 4
    # 2 COLORS: 16 col_high trees
    for ($i=0; $i -lt 16; $i++) { Write-Bits 0 4 }
    # bundle COLORS tree
    Write-Bits 0 4
    # 3 PATTERN tree
    Write-Bits 0 4
    # 4 X_OFF tree
    Write-Bits 0 4
    # 5 Y_OFF tree
    Write-Bits 0 4
    # 6,7 DC bundles have no tree
    # 8 RUN tree
    Write-Bits 0 4
    $first = $true
    for ($row=0; $row -lt $bh; $row++) {
        # BLOCK_TYPES: t=bw, run=1, value=6 (FILL)
        Write-Bits $bw 10; Write-Bits 1 1; Write-Bits 6 4
        if ($first) {
            Write-Bits 0 $subLen
        }
        # COLORS: t=bw, run=1, high nibble code, low nibble code
        Write-Bits $bw 10; Write-Bits 1 1
        $c = $rowColors[$row]
        Write-Bits (Code ($c -shr 4)) 4
        Write-Bits (Code ($c -band 15)) 4
        if ($first) {
            # PATTERN t=0 (len 10), X_OFF t=0 (10), Y_OFF t=0 (10), INTRA_DC t=0 (10), INTER_DC t=0 (10), RUN t=0 (10)
            Write-Bits 0 10; Write-Bits 0 10; Write-Bits 0 10; Write-Bits 0 10; Write-Bits 0 10; Write-Bits 0 10
        }
        $first = $false
    }
    Align32
}
function Frame {
    param([int]$y0, [int]$y1, [int]$v, [int]$u)
    $script:bytes = [System.Collections.Generic.List[byte]]::new()
    $script:acc = 0; $script:nbits = 0; $script:totalbits = 0
    Write-Bits 0 32  # skip for version >= i
    Plane 2 2 10 @($y0, $y1)   # Y
    Plane 1 1 9 @($v)         # V (streamed second for version >= h)
    Plane 1 1 9 @($u)         # U
    if ($script:nbits -gt 0) { $script:bytes.Add([byte]$script:acc) }
    $video = $script:bytes.ToArray()
    if ($Audio) {
        $pkt = [System.Collections.Generic.List[byte]]::new()
        $pkt.AddRange([BitConverter]::GetBytes([uint32]260))  # audio packet length
        $pkt.AddRange([BitConverter]::GetBytes([uint32]1920)) # decompressed bytes (reported)
        for ($i=0; $i -lt 256; $i++) { $pkt.Add(0) }          # zero bitstream = silence
        $pkt.AddRange($video)
        return ,$pkt.ToArray()
    }
    return ,$video
}
$frames = @(
    (Frame 200 60 170 90),
    (Frame 60 200 90 170),
    (Frame 128 128 128 128)
)
$headerSize = if ($Audio) { 44 + 12 + 4*4 } else { 44 + 4*4 }
$offset = $headerSize
$index = @()
foreach ($f in $frames) { $index += ($offset -bor 1); $offset += $f.Length }
$largest = ($frames | ForEach-Object { $_.Length } | Measure-Object -Maximum).Maximum
$bufList = [System.Collections.Generic.List[byte]]::new()
$bufList.AddRange([Text.Encoding]::ASCII.GetBytes("BIKi"))
$off = $headerSize + ($frames | ForEach-Object { $_.Length } | Measure-Object -Sum).Sum
U32 $bufList ([uint32]($off - 8))
U32 $bufList 3
U32 $bufList ([uint32]$largest)
U32 $bufList 3   # @16 duplicate frame count (ignored)
U32 $bufList 16; U32 $bufList 16
U32 $bufList 10; U32 $bufList 1
U32 $bufList 0  # flags
U32 $bufList ([uint32]$(if ($Audio) { 1 } else { 0 }))  # num audio tracks
if ($Audio) {
    U32 $bufList 1920  # table1: max decoded size
    $bufList.AddRange([BitConverter]::GetBytes([uint16]22050))
    $bufList.AddRange([BitConverter]::GetBytes([uint16]0x5000))  # DCT | 16-bit, mono
    U32 $bufList 0  # table3: track id
}
foreach ($i in $index) { U32 $bufList ([uint32]$i) }
U32 $bufList ([uint32]$off)  # sentinel = file size
foreach ($f in $frames) { $bufList.AddRange($f) }
[IO.File]::WriteAllBytes($OutPath, $bufList.ToArray())
"wrote $OutPath $($bufList.Count) bytes (reverse=$ReverseNibbles)"
