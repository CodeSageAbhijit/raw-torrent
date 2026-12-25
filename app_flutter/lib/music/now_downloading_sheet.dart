import 'dart:async';
import 'dart:math' as math;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

/// Showstopper Apple Music "Now Playing" full-screen sheet for any download!
/// Dynamic blurred ambient gradient, bouncing hero artwork, Apple Music scrubber,
/// and 3 bottom modes: Live Story (Lyrics-style!), Parts Grid, and People Map!
class NowDownloadingSheet extends StatefulWidget {
  final SessionModel session;
  final bool exporting;
  final VoidCallback onClose;
  final VoidCallback onTogglePause;
  final VoidCallback onExport;
  final VoidCallback onAskRemove;
  final ValueChanged<String>? onToast;
  final int initialMode;

  const NowDownloadingSheet({
    super.key,
    required this.session,
    required this.exporting,
    required this.onClose,
    required this.onTogglePause,
    required this.onExport,
    required this.onAskRemove,
    this.onToast,
    this.initialMode = 0,
  });

  @override
  State<NowDownloadingSheet> createState() => _NowDownloadingSheetState();
}

class _NowDownloadingSheetState extends State<NowDownloadingSheet> {
  int _mode = 0; // 0=Artwork, 1=Live Story (Lyrics-style), 2=Parts Grid, 3=People, 4=Files
  PieceMapModel? _pieceMap;
  List<PeerModel> _peers = const [];
  List<TorrentFileModel> _files = const [];
  final Set<int> _draftSelected = {};
  bool _filesLoaded = false;
  bool _savingFiles = false;
  String? _filesError;
  bool _stallSnoozed = false;
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _mode = widget.initialMode;
    _poll();
    _timer = Timer.periodic(const Duration(milliseconds: 900), (_) => _poll());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> _poll() async {
    try {
      if (_mode == 2) {
        final pm = await EngineBridge.pieceMap(widget.session.id);
        if (mounted && pm != null) setState(() => _pieceMap = pm);
      } else if (_mode == 3) {
        final list = await EngineBridge.peers(widget.session.id, includeAll: true);
        if (mounted) setState(() => _peers = list);
      } else if (_mode == 4) {
        final list = await EngineBridge.files(widget.session.id);
        if (mounted) {
          setState(() {
            _files = list;
            if (!_filesLoaded) {
              _draftSelected
                ..clear()
                ..addAll(list.where((f) => f.selected).map((f) => f.index));
              _filesLoaded = true;
            }
          });
        }
      }
    } catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.session;
    final cols = artworkGradientFor(s.name);
    final downloading = !s.finished && !s.isPaused;
    final frac = (s.progressPct / 100.0).clamp(0.0, 1.0);

    return Container(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [cols[0], cols[2], const Color(0xFF0A0A0D)],
          stops: const [0.0, 0.55, 1.0],
        ),
      ),
      child: SafeArea(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(24, 10, 24, 20),
          child: Column(
            children: [
              // Grabber bar
              GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: widget.onClose,
                onVerticalDragEnd: (d) {
                  if ((d.primaryVelocity ?? 0) > 250) widget.onClose();
                },
                child: Column(
                  children: [
                    Container(
                      width: 40,
                      height: 5,
                      decoration: BoxDecoration(color: const Color(0x55FFFFFF), borderRadius: BorderRadius.circular(999)),
                    ),
                    const SizedBox(height: 14),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        AMGlyph(AMIcon.chevronDown, size: 22, color: const Color(0xCCFFFFFF)),
                        Text(
                          s.finished ? 'FINISHED' : (s.isPaused ? 'PAUSED' : 'NOW DOWNLOADING'),
                          style: musicStyle(color: const Color(0xBBFFFFFF), size: 11, weight: FontWeight.w800, tracking: 1.0),
                        ),
                        GestureDetector(
                          onTap: widget.onAskRemove,
                          child: const AMGlyph(AMIcon.trash, size: 19, color: Color(0xCCFFFFFF)),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 20),

              // Center dynamic viewport: Hero Artwork / Lyrics Live Story / Parts / People
              Expanded(
                child: AnimatedSwitcher(
                  duration: const Duration(milliseconds: 260),
                  child: switch (_mode) {
                    1 => _buildLiveStory(s),
                    2 => _buildPartsOverlay(),
                    3 => _buildPeopleOverlay(),
                    4 => _buildFilesOverlay(),
                    _ => LayoutBuilder(
                        key: const ValueKey('art'),
                        builder: (_, c) {
                          final artSize = math.min(264.0, math.min(c.maxWidth * 0.78, c.maxHeight * 0.92)).clamp(120.0, 264.0);
                          return Center(
                            child: AnimatedScale(
                              duration: const Duration(milliseconds: 360),
                              curve: Curves.easeOutBack,
                              scale: downloading ? 1.0 : 0.86,
                              child: AlbumCoverArt(
                                seed: s.name,
                                size: artSize,
                                radius: 22,
                                isActive: downloading && s.downloadMbps > 0.05,
                                isFinished: s.finished,
                                bigShadow: true,
                              ),
                            ),
                          );
                        },
                      ),
                  },
                ),
              ),
              const SizedBox(height: 20),

              // Title + Live speed line (Apple Music layout!)
              Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          s.name,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: musicStyle(color: const Color(0xFFFFFFFF), size: 21, weight: FontWeight.w800, tracking: -0.4),
                        ),
                        const SizedBox(height: 3),
                        Text(
                          s.finished
                              ? '${fmtSize(s.totalBytes)} · Finished in ${fmtElapsed(s.elapsedSecs)}'
                              : '${s.downloadMbps.toStringAsFixed(1)} MB/s · ${s.live} people sharing',
                          style: musicStyle(color: const Color(0xBBFFFFFF), size: 14.5, weight: FontWeight.w500, tabular: true),
                        ),
                      ],
                    ),
                  ),
                  if (s.finished)
                    GestureDetector(
                      onTap: widget.exporting ? null : widget.onExport,
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                        decoration: BoxDecoration(color: const Color(0x28FFFFFF), borderRadius: BorderRadius.circular(999)),
                        child: Text(
                          widget.exporting ? 'Saving…' : 'Save',
                          style: musicStyle(color: const Color(0xFFFFFFFF), size: 13.5, weight: FontWeight.w700),
                        ),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 18),

              // Iconic Apple Music scrubber bar
              LayoutBuilder(
                builder: (_, c) => Container(
                  height: 7,
                  width: c.maxWidth,
                  decoration: BoxDecoration(color: const Color(0x36FFFFFF), borderRadius: BorderRadius.circular(999)),
                  alignment: Alignment.centerLeft,
                  child: AnimatedContainer(
                    duration: const Duration(milliseconds: 350),
                    width: math.max(frac > 0 ? 7 : 0, c.maxWidth * frac),
                    decoration: BoxDecoration(color: const Color(0xFFFFFFFF), borderRadius: BorderRadius.circular(999)),
                  ),
                ),
              ),
              const SizedBox(height: 7),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text('${fmtElapsed(s.elapsedSecs)} elapsed', style: musicStyle(color: const Color(0xCCFFFFFF), size: 12, weight: FontWeight.w600, tabular: true)),
                  Text('${s.progressPct.toStringAsFixed(1)}%', style: musicStyle(color: const Color(0xFFFFFFFF), size: 12, weight: FontWeight.w700, tabular: true)),
                  Text(
                    fmtEtaWithStall(
                      s.etaSecs,
                      finished: s.finished,
                      paused: s.isPaused,
                      stallStatus: s.stallStatus,
                      stallSecs: s.stallSecs,
                    ),
                    style: musicStyle(color: const Color(0xCCFFFFFF), size: 12, weight: FontWeight.w600, tabular: true),
                  ),
                ],
              ),
              const SizedBox(height: 3),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text(fmtSize(s.downloadedBytes), style: musicStyle(color: const Color(0x88FFFFFF), size: 11, tabular: true)),
                  Text(fmtRemainingMinus(s.totalBytes, s.downloadedBytes), style: musicStyle(color: const Color(0x88FFFFFF), size: 11, tabular: true)),
                ],
              ),
              const SizedBox(height: 14),
              if (!s.finished && !s.isPaused && !_stallSnoozed)
                Builder(
                  builder: (_) {
                    final warn = stallWarningInfo(
                      stallStatus: s.stallStatus,
                      stallSecs: s.stallSecs,
                      liveSeeders: s.liveSeeders,
                      errorMessage: s.errorMessage,
                    );
                    if (warn == null) return const SizedBox.shrink();
                    final accent = warn.$2 ? const Color(0xFFFF6961) : const Color(0xFFFFD60A);
                    return Container(
                      margin: const EdgeInsets.only(bottom: 12),
                      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
                      decoration: BoxDecoration(
                        color: warn.$2 ? const Color(0x33FA2D48) : const Color(0x2EFF9F0A),
                        borderRadius: BorderRadius.circular(12),
                        border: Border.all(color: accent.withValues(alpha: 0.7)),
                      ),
                      child: Row(
                        children: [
                          Expanded(
                            child: Text(
                              '⚠ ${warn.$1}',
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: musicStyle(color: accent, size: 11.5, weight: FontWeight.w700),
                            ),
                          ),
                          const SizedBox(width: 8),
                          GestureDetector(
                            onTap: () => setState(() => _stallSnoozed = true),
                            child: Container(
                              padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 5),
                              decoration: BoxDecoration(
                                color: const Color(0x33FFFFFF),
                                borderRadius: BorderRadius.circular(999),
                              ),
                              child: Text('Wait', style: musicStyle(color: const Color(0xFFFFFFFF), size: 11, weight: FontWeight.w800)),
                            ),
                          ),
                          const SizedBox(width: 6),
                          GestureDetector(
                            onTap: widget.onAskRemove,
                            child: Container(
                              padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 5),
                              decoration: BoxDecoration(
                                color: const Color(0xFFFA2D48),
                                borderRadius: BorderRadius.circular(999),
                              ),
                              child: Text('Delete', style: musicStyle(color: const Color(0xFFFFFFFF), size: 11, weight: FontWeight.w800)),
                            ),
                          ),
                        ],
                      ),
                    );
                  },
                ),

              // Big Apple Music Transport Controls
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceEvenly,
                children: [
                  _TransportIcon(
                    icon: AMIcon.grid,
                    active: _mode == 2,
                    onTap: () {
                      setState(() => _mode = _mode == 2 ? 0 : 2);
                      _poll();
                    },
                  ),
                  GestureDetector(
                    onTap: () {
                      HapticFeedback.mediumImpact();
                      if (s.finished) {
                        if (!widget.exporting) widget.onExport();
                      } else {
                        widget.onTogglePause();
                      }
                    },
                    child: Container(
                      width: 74,
                      height: 74,
                      alignment: Alignment.center,
                      decoration: const BoxDecoration(color: Color(0x28FFFFFF), shape: BoxShape.circle),
                      child: AMGlyph(
                        s.finished ? AMIcon.share : (s.isPaused ? AMIcon.play : AMIcon.pause),
                        size: 32,
                        color: const Color(0xFFFFFFFF),
                      ),
                    ),
                  ),
                  _TransportIcon(
                    icon: AMIcon.people,
                    active: _mode == 3,
                    onTap: () {
                      setState(() => _mode = _mode == 3 ? 0 : 3);
                      _poll();
                    },
                  ),
                ],
              ),
              const SizedBox(height: 22),

              // Bottom Apple Music mode pills (scrollable on narrow phones!)
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    _BottomTogglePill('Story', _mode == 1, () => setState(() => _mode = _mode == 1 ? 0 : 1)),
                    const SizedBox(width: 10),
                    _BottomTogglePill('Parts', _mode == 2, () {
                      setState(() => _mode = _mode == 2 ? 0 : 2);
                      _poll();
                    }),
                    const SizedBox(width: 10),
                    _BottomTogglePill('People', _mode == 3, () {
                      setState(() => _mode = _mode == 3 ? 0 : 3);
                      _poll();
                    }),
                    const SizedBox(width: 10),
                    _BottomTogglePill('Files', _mode == 4, () {
                      setState(() => _mode = _mode == 4 ? 0 : 4);
                      _poll();
                    }),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  /// Apple Music "Live Lyrics" style human story of what's happening right now!
  Widget _buildLiveStory(SessionModel s) {
    final step = s.finished
        ? 4
        : s.progressPct >= 90
            ? 3
            : s.downloadMbps > 0.2
                ? 2
                : s.live > 0
                    ? 1
                    : 0;
    final lines = [
      'Finding people with your file…',
      'Connected to ${s.live} sharers',
      'Streaming at ${s.downloadMbps.toStringAsFixed(1)} MB/s',
      'Finishing the final pieces',
      'Every piece checked & complete!',
    ];
    return Center(
      key: const ValueKey('story'),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: List.generate(lines.length, (i) {
          final current = i == step;
          final past = i < step;
          return Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: AnimatedDefaultTextStyle(
              duration: const Duration(milliseconds: 280),
              style: musicStyle(
                color: current
                    ? const Color(0xFFFFFFFF)
                    : past
                        ? const Color(0x99FFFFFF)
                        : const Color(0x44FFFFFF),
                size: current ? 26 : 19,
                weight: current ? FontWeight.w800 : FontWeight.w600,
                tracking: -0.5,
                height: 1.15,
              ),
              child: Text(lines[i]),
            ),
          );
        }),
      ),
    );
  }

  Widget _buildPartsOverlay() {
    final pm = _pieceMap;
    if (pm == null || pm.totalPieces <= 0) {
      return Center(child: Text('Loading file parts…', style: musicStyle(color: const Color(0xAAFFFFFF), size: 15)));
    }
    return ClipRRect(
      key: const ValueKey('parts'),
      borderRadius: BorderRadius.circular(20),
      child: Container(
        color: const Color(0x33000000),
        padding: const EdgeInsets.all(14),
        child: InteractiveViewer(
          maxScale: 5,
          child: CustomPaint(size: Size.infinite, painter: _LightPartsPainter(pm)),
        ),
      ),
    );
  }

  Widget _buildPeopleOverlay() {
    if (_peers.isEmpty) {
      return Center(child: Text('Looking for people sharing…', style: musicStyle(color: const Color(0xAAFFFFFF), size: 15)));
    }
    return Container(
      key: const ValueKey('people'),
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(color: const Color(0x28000000), borderRadius: BorderRadius.circular(20)),
      child: ListView.builder(
        itemCount: _peers.take(24).length,
        itemBuilder: (_, i) {
          final peer = _peers[i];
          return Padding(
            padding: const EdgeInsets.symmetric(vertical: 7),
            child: Row(
              children: [
                Container(
                  width: 8,
                  height: 8,
                  decoration: BoxDecoration(
                    color: peer.stage >= 4 ? const Color(0xFF30D158) : const Color(0xFFFFD60A),
                    shape: BoxShape.circle,
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    peer.friendlyName,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: musicStyle(color: const Color(0xFFFFFFFF), size: 14, weight: FontWeight.w600),
                  ),
                ),
                Text(fmtSize(peer.downloadedBytes), style: musicStyle(color: const Color(0xBBFFFFFF), size: 12.5, tabular: true)),
              ],
            ),
          );
        },
      ),
    );
  }

  static (String name, String folder) _splitPath(String raw) {
    final norm = raw.replaceAll('\\', '/');
    final idx = norm.lastIndexOf('/');
    if (idx < 0) return (norm, '');
    final name = norm.substring(idx + 1);
    return (name.isEmpty ? norm : name, norm.substring(0, idx));
  }

  static String _fileGroup(String raw) {
    final norm = raw.replaceAll('\\', '/');
    final name = norm.split('/').last;
    final dot = name.lastIndexOf('.');
    final ext = dot >= 0 ? name.substring(dot + 1).toLowerCase() : '';
    if (const {'mp4', 'mkv', 'avi', 'mov', 'webm', 'wmv', 'm4v'}.contains(ext)) return 'video';
    if (const {'mp3', 'flac', 'wav', 'aac', 'ogg', 'm4a', 'opus'}.contains(ext)) return 'audio';
    if (const {'pdf', 'epub', 'txt', 'md', 'docx', 'doc', 'mobi', 'djvu', 'nfo'}.contains(ext)) return 'docs';
    if (const {'gguf', 'safetensors', 'bin', 'pt', 'pth', 'onnx', 'parquet', 'csv', 'jsonl', 'json', 'tar', 'gz', 'zip', '7z', 'iso'}.contains(ext)) return 'data';
    return 'other';
  }

  static (String label, Color color) _fileBadge(String raw) => switch (_fileGroup(raw)) {
        'video' => ('VID', const Color(0xFFFA243C)),
        'audio' => ('AUD', const Color(0xFFFF9F0A)),
        'docs' => ('DOC', const Color(0xFF0A84FF)),
        'data' => ('DAT', const Color(0xFF30D158)),
        _ => ('FILE', const Color(0xFFAEAEB2)),
      };

  Widget _buildFilesOverlay() {
    if (_files.isEmpty) {
      return Center(
        key: const ValueKey('files-empty'),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              'Resolving torrent metadata…',
              style: musicStyle(color: const Color(0xEEFFFFFF), size: 15, weight: FontWeight.w700),
            ),
            const SizedBox(height: 6),
            Text(
              'File list appears automatically once peers respond.',
              style: musicStyle(color: const Color(0x99FFFFFF), size: 12.5),
            ),
          ],
        ),
      );
    }

    final totalBytes = _files.fold<int>(0, (sum, f) => sum + f.length);
    final selectedBytes = _files
        .where((f) => _draftSelected.contains(f.index))
        .fold<int>(0, (sum, f) => sum + f.length);
    final selFrac = totalBytes > 0 ? (selectedBytes / totalBytes).clamp(0.0, 1.0) : 0.0;
    final canApply = _draftSelected.isNotEmpty && !_savingFiles;
    final groups = [
      ('Video', _files.where((f) => _fileGroup(f.path) == 'video').map((f) => f.index).toList()),
      ('Audio', _files.where((f) => _fileGroup(f.path) == 'audio').map((f) => f.index).toList()),
      ('Docs', _files.where((f) => _fileGroup(f.path) == 'docs').map((f) => f.index).toList()),
      ('Data', _files.where((f) => _fileGroup(f.path) == 'data').map((f) => f.index).toList()),
    ].where((g) => g.$2.isNotEmpty).toList();

    return Container(
      key: const ValueKey('files'),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(color: const Color(0x44000000), borderRadius: BorderRadius.circular(20)),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      '${_draftSelected.length} of ${_files.length} files · ${fmtSize(selectedBytes)} / ${fmtSize(totalBytes)}',
                      style: musicStyle(color: const Color(0xFFFFFFFF), size: 13, weight: FontWeight.w800, tabular: true),
                    ),
                    if (_draftSelected.isEmpty)
                      Text(
                        'Select at least 1 file',
                        style: musicStyle(color: const Color(0xFFFF6B4A), size: 11, weight: FontWeight.w700),
                      ),
                  ],
                ),
              ),
              GestureDetector(
                onTap: !canApply
                    ? () => setState(() => _filesError = 'Select at least 1 file to download.')
                    : () async {
                        setState(() {
                          _savingFiles = true;
                          _filesError = null;
                        });
                        final sorted = _draftSelected.toList()..sort();
                        final (ok, err) = await EngineBridge.setSelectedFiles(widget.session.id, sorted);
                        if (!mounted) return;
                        setState(() {
                          _savingFiles = false;
                          if (ok) {
                            _filesError = null;
                            _filesLoaded = false;
                          } else {
                            _filesError = err.isNotEmpty ? err : 'Could not update file selection.';
                          }
                        });
                        if (ok) {
                          widget.onToast?.call('Updated: downloading ${sorted.length} file(s)');
                          _poll();
                        }
                      },
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 13, vertical: 6),
                  decoration: BoxDecoration(
                    color: canApply ? const Color(0xFFFFFFFF) : const Color(0x33FFFFFF),
                    borderRadius: BorderRadius.circular(999),
                  ),
                  child: Text(
                    _savingFiles ? 'Saving…' : 'Apply',
                    style: musicStyle(
                      color: canApply ? const Color(0xFF000000) : const Color(0x88FFFFFF),
                      size: 11.5,
                      weight: FontWeight.w800,
                    ),
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          LayoutBuilder(
            builder: (_, c) => Container(
              height: 5,
              width: c.maxWidth,
              decoration: BoxDecoration(color: const Color(0x2EFFFFFF), borderRadius: BorderRadius.circular(999)),
              alignment: Alignment.centerLeft,
              child: Container(
                height: 5,
                width: c.maxWidth * selFrac,
                decoration: BoxDecoration(color: const Color(0xFF30D158), borderRadius: BorderRadius.circular(999)),
              ),
            ),
          ),
          const SizedBox(height: 8),
          SizedBox(
            height: 28,
            child: ListView(
              scrollDirection: Axis.horizontal,
              children: [
                _FileFilterChip('All', const Color(0xFF30D158), () {
                  setState(() {
                    _draftSelected.addAll(_files.map((f) => f.index));
                    _filesError = null;
                  });
                }),
                _FileFilterChip('None', const Color(0xCCFFFFFF), () {
                  setState(() => _draftSelected.clear());
                }),
                _FileFilterChip('Invert', const Color(0xCCFFFFFF), () {
                  setState(() {
                    final next = _files
                        .where((f) => !_draftSelected.contains(f.index))
                        .map((f) => f.index)
                        .toSet();
                    _draftSelected
                      ..clear()
                      ..addAll(next);
                  });
                }),
                for (final (label, ids) in groups)
                  _FileFilterChip('$label (${ids.length})', const Color(0xFFFFFFFF), () {
                    setState(() {
                      _draftSelected
                        ..clear()
                        ..addAll(ids);
                      _filesError = null;
                    });
                  }),
              ],
            ),
          ),
          if (_filesError != null) ...[
            const SizedBox(height: 6),
            Text(
              _filesError!,
              style: musicStyle(color: const Color(0xFFFF6B4A), size: 11.5, weight: FontWeight.w700),
            ),
          ],
          const SizedBox(height: 8),
          Expanded(
            child: ListView.builder(
              itemCount: _files.length,
              itemBuilder: (_, i) {
                final f = _files[i];
                final checked = _draftSelected.contains(f.index);
                final (fname, folder) = _splitPath(f.path);
                final (badgeLbl, badgeCol) = _fileBadge(f.path);
                final pFrac = (f.progressPct / 100.0).clamp(0.0, 1.0);
                return GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () {
                    HapticFeedback.selectionClick();
                    setState(() {
                      if (checked) {
                        _draftSelected.remove(f.index);
                      } else {
                        _draftSelected.add(f.index);
                        _filesError = null;
                      }
                    });
                  },
                  child: Container(
                    margin: const EdgeInsets.only(bottom: 6),
                    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                    decoration: BoxDecoration(
                      color: checked ? const Color(0x1EFFFFFF) : const Color(0x0BFFFFFF),
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: Row(
                      children: [
                        Container(
                          width: 21,
                          height: 21,
                          alignment: Alignment.center,
                          decoration: BoxDecoration(
                            color: checked ? const Color(0xFF30D158) : const Color(0x1EFFFFFF),
                            borderRadius: BorderRadius.circular(6),
                            border: Border.all(color: checked ? const Color(0xFF30D158) : const Color(0x55FFFFFF)),
                          ),
                          child: checked
                              ? const AMGlyph(AMIcon.check, size: 12.5, color: Color(0xFF000000), strokeWidth: 2.6)
                              : null,
                        ),
                        const SizedBox(width: 8),
                        Container(
                          padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 2),
                          decoration: BoxDecoration(
                            color: badgeCol.withValues(alpha: 0.22),
                            borderRadius: BorderRadius.circular(5),
                          ),
                          child: Text(
                            badgeLbl,
                            style: musicStyle(color: badgeCol, size: 9.5, weight: FontWeight.w800),
                          ),
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                fname,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: musicStyle(
                                  color: checked ? const Color(0xFFFFFFFF) : const Color(0x88FFFFFF),
                                  size: 13,
                                  weight: FontWeight.w700,
                                ),
                              ),
                              if (folder.isNotEmpty)
                                Text(
                                  folder,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: musicStyle(color: const Color(0x77FFFFFF), size: 10.5),
                                ),
                              const SizedBox(height: 4),
                              LayoutBuilder(
                                builder: (_, c) => Container(
                                  height: 3,
                                  width: c.maxWidth,
                                  decoration: BoxDecoration(
                                    color: const Color(0x26FFFFFF),
                                    borderRadius: BorderRadius.circular(999),
                                  ),
                                  alignment: Alignment.centerLeft,
                                  child: Container(
                                    height: 3,
                                    width: c.maxWidth * pFrac,
                                    decoration: BoxDecoration(
                                      color: checked ? const Color(0xFF30D158) : const Color(0x55FFFFFF),
                                      borderRadius: BorderRadius.circular(999),
                                    ),
                                  ),
                                ),
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(width: 8),
                        Column(
                          crossAxisAlignment: CrossAxisAlignment.end,
                          children: [
                            Text(
                              fmtSize(f.length),
                              style: musicStyle(color: const Color(0xEEFFFFFF), size: 11.5, weight: FontWeight.w700, tabular: true),
                            ),
                            Text(
                              '${f.progressPct.round()}%',
                              style: musicStyle(color: const Color(0x88FFFFFF), size: 10.5, tabular: true),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}

class _FileFilterChip extends StatelessWidget {
  final String label;
  final Color color;
  final VoidCallback onTap;
  const _FileFilterChip(this.label, this.color, this.onTap);

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: () {
        HapticFeedback.selectionClick();
        onTap();
      },
      child: Container(
        margin: const EdgeInsets.only(right: 6),
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: const Color(0x22FFFFFF),
          borderRadius: BorderRadius.circular(999),
        ),
        child: Text(
          label,
          style: musicStyle(color: color, size: 11, weight: FontWeight.w800),
        ),
      ),
    );
  }
}

class _TransportIcon extends StatelessWidget {
  final AMIcon icon;
  final bool active;
  final VoidCallback onTap;
  const _TransportIcon({required this.icon, required this.active, required this.onTap});

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: () {
        HapticFeedback.selectionClick();
        onTap();
      },
      child: Container(
        width: 48,
        height: 48,
        alignment: Alignment.center,
        decoration: BoxDecoration(color: active ? const Color(0x33FFFFFF) : const Color(0x00FFFFFF), shape: BoxShape.circle),
        child: AMGlyph(icon, size: 23, color: active ? const Color(0xFFFFFFFF) : const Color(0xAAFFFFFF)),
      ),
    );
  }
}

class _BottomTogglePill extends StatelessWidget {
  final String label;
  final bool active;
  final VoidCallback onTap;
  const _BottomTogglePill(this.label, this.active, this.onTap);

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: () {
        HapticFeedback.selectionClick();
        onTap();
      },
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
        decoration: BoxDecoration(
          color: active ? const Color(0xFFFFFFFF) : const Color(0x22FFFFFF),
          borderRadius: BorderRadius.circular(999),
        ),
        child: Text(
          label,
          style: musicStyle(color: active ? const Color(0xFF000000) : const Color(0xFFFFFFFF), size: 12.5, weight: FontWeight.w700),
        ),
      ),
    );
  }
}

class _LightPartsPainter extends CustomPainter {
  final PieceMapModel data;
  _LightPartsPainter(this.data);

  @override
  void paint(Canvas canvas, Size size) {
    final total = data.totalPieces;
    final aspect = (size.width / math.max(1.0, size.height)).clamp(0.4, 3.0);
    final cols = math.max(1, math.sqrt(total * aspect).ceil());
    final rows = math.max(1, (total / cols).ceil());
    final cw = size.width / cols;
    final ch = size.height / rows;
    final gap = cw > 5 ? 1.5 : 0.0;
    for (var i = 0; i < total; i++) {
      final col = data.hasPiece(i)
          ? const Color(0xFF30D158)
          : data.inflight.contains(i)
              ? const Color(0xFFFFD60A)
              : const Color(0x2EFFFFFF);
      canvas.drawRRect(
        RRect.fromRectAndRadius(Rect.fromLTWH((i % cols) * cw, (i / cols).floor() * ch, math.max(1, cw - gap), math.max(1, ch - gap)), const Radius.circular(2)),
        Paint()..color = col,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _LightPartsPainter old) => true;
}
