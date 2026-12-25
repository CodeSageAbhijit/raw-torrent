import 'dart:async';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'engine_bridge.dart';
import 'updater.dart';
import 'music/apple_components.dart';
import 'music/apple_theme.dart';
import 'music/discover_page.dart';
import 'music/home_page.dart';
import 'music/live_page.dart';
import 'music/now_downloading_sheet.dart';
import 'music/protocol_movie_sheet.dart';
import 'music/queue_page.dart';
import 'music/settings_page.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const RawTorrentMusicApp());
}

class RawTorrentMusicApp extends StatefulWidget {
  const RawTorrentMusicApp({super.key});

  @override
  State<RawTorrentMusicApp> createState() => _RawTorrentMusicAppState();
}

class _RawTorrentMusicAppState extends State<RawTorrentMusicApp> {
  AppSettings _settings = const AppSettings();
  SnapshotModel _snapshot = const SnapshotModel();
  final List<double> _speedHistory = [];
  final Set<int> _exportingIds = {};
  final TextEditingController _linkCtrl = TextEditingController();

  double _peakMbps = 0.0;
  int _tab = 0; // 0=Home, 1=Discover, 2=Queue, 3=Live, 4=Settings
  int? _expandedId;
  int _expandedInitialMode = 0;
  final List<int> _pendingFilePickIds = [];
  bool _engineReady = false;
  String? _engineError;
  String? _lastError;
  String? _toastMsg;
  bool _toastErr = false;
  Timer? _toastTimer;
  Timer? _pollTimer;

  bool _showAdd = false;
  bool _showMovie = false;
  bool _uiOff = false;
  SessionModel? _moreTarget;
  SessionModel? _deleteTarget;

  String _version = '0.2.1';
  String _downloadPath = '';
  double _ramGiB = 6.0;
  UpdateInfo? _availableUpdate;
  bool _updateBusy = false;
  String? _updateError;

  @override
  void initState() {
    super.initState();
    EngineBridge.setMagnetListener(_addMagnet);
    _boot();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    _toastTimer?.cancel();
    _linkCtrl.dispose();
    super.dispose();
  }

  Future<void> _boot() async {
    try {
      final prefs = await EngineBridge.loadPrefs();
      if (mounted) setState(() => _settings = prefs);
    } catch (_) {}
    try {
      final info = await EngineBridge.init();
      final ok = (info['ok'] as bool?) ?? false;
      if (mounted) {
        setState(() {
          _engineReady = ok;
          _version = (info['version'] as String?) ?? '0.2.1';
          _downloadPath = (info['downloadPath'] as String?) ?? '';
          _ramGiB = (info['ramGiB'] as num?)?.toDouble() ?? 6.0;
          final err = (info['error'] as String?) ?? '';
          _engineError = ok ? null : (err.isNotEmpty ? err : 'Engine failed to start');
          if (!ok && _engineError != null) _lastError = _engineError;
        });
      }
      final m = (info['initialMagnet'] as String?) ?? '';
      if (ok && m.isNotEmpty) await _addMagnet(m);
      _startPolling();
      unawaited(_checkForUpdate());
    } catch (e) {
      if (mounted) {
        setState(() {
          _engineError = e.toString();
          _lastError = e.toString();
        });
      }
    }
  }

  void _startPolling() {
    _pollTimer?.cancel();
    _pollTimer = Timer.periodic(Duration(milliseconds: _uiOff ? 1000 : 520), (_) => _poll());
  }

  Future<void> _checkForUpdate() async {
    try {
      final info = await AppUpdater.checkForUpdate();
      if (mounted && info != null) {
        setState(() => _availableUpdate = info);
      }
    } catch (_) {}
  }

  Future<void> _installUpdate() async {
    final upd = _availableUpdate;
    if (upd == null || _updateBusy) return;
    _sfx('click');
    setState(() {
      _updateBusy = true;
      _updateError = null;
    });
    final (ok, msg) = await EngineBridge.downloadAndInstallUpdate(upd.apkUrl, upd.sha256Url);
    if (!mounted) return;
    setState(() {
      _updateBusy = false;
      _updateError = ok ? null : msg;
    });
    _toast(msg, error: !ok);
  }

  Future<void> _poll() async {
    if (!_engineReady) return;
    try {
      final next = await EngineBridge.snapshot();
      if (!mounted) return;
      setState(() {
        _snapshot = next;
        if (!_uiOff) {
          if (next.totalDownloadMbps > _peakMbps) _peakMbps = next.totalDownloadMbps;
          _speedHistory.add(next.totalDownloadMbps);
          if (_speedHistory.length > 56) _speedHistory.removeAt(0);
        }
      });
      // Auto-open the Files selector for newly added multi-file torrents!
      if (_expandedId == null && _pendingFilePickIds.isNotEmpty) {
        final pid = _pendingFilePickIds.first;
        final files = await EngineBridge.files(pid);
        if (files.isNotEmpty) {
          _pendingFilePickIds.removeAt(0);
          if (mounted && files.length > 1) {
            setState(() {
              _expandedInitialMode = 4; // Files tab
              _expandedId = pid;
            });
          }
        }
      }
    } catch (_) {}
  }

  void _sfx(String kind) {
    if (_settings.soundEffects) {
      EngineBridge.playSound(kind);
    }
  }

  void _toast(String msg, {bool error = false}) {
    _toastTimer?.cancel();
    if (error) _sfx('error');
    if (!mounted) return;
    setState(() {
      _toastMsg = msg;
      _toastErr = error;
      if (error) _lastError = msg;
    });
    _toastTimer = Timer(const Duration(seconds: 3), () {
      if (mounted) setState(() => _toastMsg = null);
    });
  }

  Future<void> _save(AppSettings next) async {
    setState(() => _settings = next);
    try {
      await EngineBridge.savePrefs(next);
    } catch (_) {}
  }

  Future<void> _addMagnet(String uri) async {
    final t = uri.trim();
    if (!t.startsWith('magnet:?')) {
      _toast('Please paste a valid magnet link', error: true);
      return;
    }
    final (id, err) = await EngineBridge.addMagnet(t);
    if (id >= 0) {
      _linkCtrl.clear();
      _pendingFilePickIds.add(id);
      _toast('Added to Downloads');
      await _poll();
    } else {
      _toast(err.isNotEmpty ? err : 'Could not add link', error: true);
    }
  }

  Future<void> _pickFile() async {
    final (cancelled, id, err) = await EngineBridge.pickTorrent();
    if (cancelled) return;
    if (id >= 0) {
      _pendingFilePickIds.add(id);
      _toast('Added to Downloads');
      await _poll();
    } else {
      _toast(err.isNotEmpty ? err : 'Could not read file', error: true);
    }
  }

  Future<void> _openAdd() async {
    _sfx('click');
    try {
      final clip = await EngineBridge.getClipboard();
      if (clip.startsWith('magnet:?')) _linkCtrl.text = clip;
    } catch (_) {}
    if (mounted) setState(() => _showAdd = true);
  }

  void _enterUiOff() {
    _sfx('uoff');
    setState(() {
      _uiOff = true;
      _expandedId = null;
      _showAdd = false;
      _moreTarget = null;
      _deleteTarget = null;
    });
    _startPolling();
  }

  void _exitUiOff() {
    _sfx('toggle');
    setState(() => _uiOff = false);
    _startPolling();
  }

  @override
  Widget build(BuildContext context) {
    final sysDark = WidgetsBinding.instance.platformDispatcher.platformBrightness == Brightness.dark;
    final isDark = switch (_settings.themeMode) {
      1 => false,
      2 => true,
      _ => sysDark,
    };
    final p = isDark ? MusicPalette.dark : MusicPalette.light;

    SystemChrome.setSystemUIOverlayStyle(SystemUiOverlayStyle(
      statusBarColor: const Color(0x00000000),
      statusBarIconBrightness: isDark ? Brightness.light : Brightness.dark,
      systemNavigationBarColor: const Color(0x00000000),
      systemNavigationBarIconBrightness: isDark ? Brightness.light : Brightness.dark,
    ));

    return MusicTheme(
      palette: p,
      child: WidgetsApp(
        color: p.accent,
        title: 'RawTorrent',
        debugShowCheckedModeBanner: false,
        textStyle: musicStyle(color: p.text, size: 15),
        pageRouteBuilder: <T>(settings, builder) => PageRouteBuilder<T>(
          settings: settings,
          pageBuilder: (ctx, _, _) => builder(ctx),
        ),
        home: _uiOff ? _buildUiOffScreen() : _buildHome(p, isDark),
      ),
    );
  }

  Widget _buildHome(MusicPalette p, bool isDark) {
    final sessions = _snapshot.sessions;
    final miniSession = sessions.where((s) => !s.finished).firstOrNull ?? sessions.firstOrNull;
    final expanded = _expandedId == null ? null : sessions.where((s) => s.id == _expandedId).firstOrNull;

    return AnimatedContainer(
      duration: const Duration(milliseconds: 240),
      color: p.bg,
      child: Stack(
        children: [
          Positioned.fill(
            child: AnimatedSwitcher(
              duration: const Duration(milliseconds: 200),
              child: switch (_tab) {
                1 => DiscoverPage(
                    key: const ValueKey('discover'),
                    isDark: isDark,
                    onToggleTheme: () {
                      _sfx('click');
                      _save(_settings.copyWith(themeMode: isDark ? 1 : 2));
                    },
                    onAdded: (title) async {
                      _sfx('add');
                      _toast('Started: $title');
                      await _poll();
                    },
                    onError: (msg) => _toast(msg, error: true),
                  ),
                2 => QueuePage(
                    key: const ValueKey('queue'),
                    snapshot: _snapshot,
                    isDark: isDark,
                    onToggleTheme: () {
                      _sfx('click');
                      _save(_settings.copyWith(themeMode: isDark ? 1 : 2));
                    },
                    onAddTap: _openAdd,
                    onPauseAll: () async {
                      _sfx('click');
                      final n = await EngineBridge.pauseAll();
                      _toast('Paused $n item(s)');
                      await _poll();
                    },
                    onResumeAll: () async {
                      _sfx('click');
                      final n = await EngineBridge.resumeAll();
                      _toast('Resumed $n item(s)');
                      await _poll();
                    },
                    onOpenPlayer: (s) {
                      _sfx('click');
                      setState(() => _expandedId = s.id);
                    },
                    onMore: (s) {
                      _sfx('click');
                      setState(() => _moreTarget = s);
                    },
                  ),
                3 => LivePage(
                    key: const ValueKey('live'),
                    snapshot: _snapshot,
                    speedHistory: _speedHistory,
                    isDark: isDark,
                    onToggleTheme: () {
                      _sfx('toggle');
                      _save(_settings.copyWith(themeMode: isDark ? 1 : 2));
                    },
                    onOpenMovie: () {
                      _sfx('nav');
                      setState(() => _showMovie = true);
                    },
                  ),
                4 => SettingsPage(
                    key: const ValueKey('settings'),
                    settings: _settings,
                    version: _version,
                    downloadPath: _downloadPath,
                    ramGiB: _ramGiB,
                    lastError: _lastError,
                    isDark: isDark,
                    onToggleTheme: () {
                      _sfx('click');
                      _save(_settings.copyWith(themeMode: isDark ? 1 : 2));
                    },
                    onChange: (next) {
                      _sfx('click');
                      _save(next);
                    },
                    onEnterUiOff: _enterUiOff,
                  ),
                _ => HomePage(
                    key: const ValueKey('home'),
                    snapshot: _snapshot,
                    speedHistory: _speedHistory,
                    peakMbps: _peakMbps,
                    isDark: isDark,
                    engineReady: _engineReady,
                    engineError: _engineError,
                    onToggleTheme: () {
                      _sfx('click');
                      _save(_settings.copyWith(themeMode: isDark ? 1 : 2));
                    },
                    onAddTap: _openAdd,
                    onRetryEngine: _boot,
                    onOpenQueue: () {
                      _sfx('click');
                      setState(() => _tab = 2);
                    },
                    onOpenLive: () {
                      _sfx('click');
                      setState(() => _tab = 3);
                    },
                    onOpenPlayer: (s) {
                      _sfx('click');
                      setState(() => _expandedId = s.id);
                    },
                    onMore: (s) {
                      _sfx('click');
                      setState(() => _moreTarget = s);
                    },
                  ),
              },
            ),
          ),

          Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (miniSession != null && expanded == null)
                  AppleMiniPlayer(
                    session: miniSession,
                    onExpand: () {
                      _sfx('click');
                      setState(() => _expandedId = miniSession.id);
                    },
                    onTogglePause: () async {
                      _sfx('click');
                      if (miniSession.isPaused) {
                        await EngineBridge.resume(miniSession.id);
                      } else {
                        await EngineBridge.pause(miniSession.id);
                      }
                      await _poll();
                    },
                  ),
                AppleTabBar(
                  selected: _tab,
                  onSelect: (i) {
                    if (i != _tab) _sfx('nav');
                    setState(() => _tab = i);
                  },
                ),
              ],
            ),
          ),

          if (expanded != null)
            Positioned.fill(
              child: NowDownloadingSheet(
                key: ValueKey('sheet-${expanded.id}-$_expandedInitialMode'),
                session: expanded,
                initialMode: _expandedInitialMode,
                exporting: _exportingIds.contains(expanded.id),
                onClose: () => setState(() {
                  _expandedId = null;
                  _expandedInitialMode = 0;
                }),
                onTogglePause: () async {
                  _sfx('click');
                  if (expanded.isPaused) {
                    await EngineBridge.resume(expanded.id);
                  } else {
                    await EngineBridge.pause(expanded.id);
                  }
                  await _poll();
                },
                onExport: () async {
                  setState(() => _exportingIds.add(expanded.id));
                  final (ok, msg) = await EngineBridge.exportFile(expanded.name);
                  if (!mounted) return;
                  setState(() => _exportingIds.remove(expanded.id));
                  _toast(msg, error: !ok);
                },
                onAskRemove: () => setState(() => _deleteTarget = expanded),
              ),
            ),

          if (_availableUpdate != null && expanded == null)
            SafeArea(
              child: Align(
                alignment: Alignment.topCenter,
                child: Container(
                  margin: EdgeInsets.fromLTRB(16, _toastMsg != null ? 58 : 8, 16, 0),
                  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                  decoration: BoxDecoration(
                    color: p.isDark ? p.cardElevated : const Color(0xFFFFFFFF),
                    borderRadius: BorderRadius.circular(14),
                    border: Border.all(color: p.accent.withValues(alpha: 0.45)),
                    boxShadow: [BoxShadow(color: p.shadow, blurRadius: 16, offset: const Offset(0, 6))],
                  ),
                  child: Row(
                    children: [
                      Expanded(
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              'Update ${_availableUpdate!.version} available · SHA-256 verified',
                              style: musicStyle(color: p.text, size: 12.5, weight: FontWeight.w700),
                            ),
                            if (_updateError != null)
                              Padding(
                                padding: const EdgeInsets.only(top: 2),
                                child: Text(
                                  _updateError!,
                                  maxLines: 2,
                                  overflow: TextOverflow.ellipsis,
                                  style: musicStyle(color: p.accent, size: 11.5),
                                ),
                              ),
                          ],
                        ),
                      ),
                      const SizedBox(width: 10),
                      AppleButton(
                        label: _updateBusy
                            ? 'Verifying…'
                            : (_updateError != null ? 'Retry' : 'Update'),
                        color: p.accent,
                        onTap: _installUpdate,
                      ),
                      const SizedBox(width: 4),
                      GestureDetector(
                        onTap: () => setState(() => _availableUpdate = null),
                        child: Padding(
                          padding: const EdgeInsets.all(4),
                          child: AMGlyph(AMIcon.close, size: 14, color: p.textSecondary),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),

          if (_toastMsg != null)
            SafeArea(
              child: Align(
                alignment: Alignment.topCenter,
                child: GestureDetector(
                  onTap: () => setState(() => _toastMsg = null),
                  child: Container(
                    margin: const EdgeInsets.fromLTRB(20, 8, 20, 0),
                    padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
                    decoration: BoxDecoration(
                      color: p.isDark ? p.cardElevated : const Color(0xFF1C1C1E),
                      borderRadius: BorderRadius.circular(999),
                      boxShadow: [BoxShadow(color: p.shadow, blurRadius: 16, offset: const Offset(0, 6))],
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        AMGlyph(_toastErr ? AMIcon.close : AMIcon.check, size: 15, color: _toastErr ? p.accent : p.green),
                        const SizedBox(width: 8),
                        Flexible(
                          child: Text(_toastMsg!, style: musicStyle(color: const Color(0xFFFFFFFF), size: 13, weight: FontWeight.w600)),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),

          if (_showAdd)
            Positioned.fill(
              child: AppleModalSheet(
                onDismiss: () => setState(() => _showAdd = false),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text('Add a Download', style: musicStyle(color: p.text, size: 22, weight: FontWeight.w800, tracking: -0.5)),
                    const SizedBox(height: 4),
                    Text('Paste a magnet link or choose a .torrent file.', style: musicStyle(color: p.textSecondary, size: 13.5)),
                    const SizedBox(height: 14),
                    AppleInputBar(
                      controller: _linkCtrl,
                      placeholder: 'magnet:?xt=urn:btih:…',
                      icon: AMIcon.link,
                      onPaste: () async {
                        final t = await EngineBridge.getClipboard();
                        if (t.isNotEmpty) _linkCtrl.text = t;
                      },
                    ),
                    const SizedBox(height: 14),
                    Row(
                      children: [
                        Expanded(
                          child: AppleButton(
                            label: 'Choose File',
                            icon: AMIcon.file,
                            color: p.fill,
                            textColor: p.text,
                            expand: true,
                            onTap: () {
                              setState(() => _showAdd = false);
                              _pickFile();
                            },
                          ),
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: AppleButton(
                            label: 'Start',
                            icon: AMIcon.download,
                            color: p.accent,
                            expand: true,
                            onTap: () {
                              setState(() => _showAdd = false);
                              _addMagnet(_linkCtrl.text);
                            },
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),

          if (_moreTarget != null)
            Positioned.fill(
              child: AppleModalSheet(
                onDismiss: () => setState(() => _moreTarget = null),
                child: Builder(
                  builder: (_) {
                    final s = _moreTarget!;
                    return Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            AlbumCoverArt(seed: s.name, size: 48, radius: 10, isFinished: s.finished),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(s.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: musicStyle(color: p.text, size: 16, weight: FontWeight.w700)),
                                  Text(fmtSize(s.totalBytes), style: musicStyle(color: p.textSecondary, size: 13)),
                                ],
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 16),
                        if (!s.finished)
                          AppleButton(
                            label: s.isPaused ? 'Resume Download' : 'Pause Download',
                            icon: s.isPaused ? AMIcon.play : AMIcon.pause,
                            color: p.fill,
                            textColor: p.text,
                            expand: true,
                            onTap: () async {
                              _sfx('click');
                              setState(() => _moreTarget = null);
                              if (s.isPaused) {
                                await EngineBridge.resume(s.id);
                              } else {
                                await EngineBridge.pause(s.id);
                              }
                              await _poll();
                            },
                          )
                        else
                          AppleButton(
                            label: 'Save to Downloads',
                            icon: AMIcon.share,
                            color: p.green,
                            expand: true,
                            onTap: () async {
                              setState(() {
                                _moreTarget = null;
                                _exportingIds.add(s.id);
                              });
                              final (ok, msg) = await EngineBridge.exportFile(s.name);
                              if (!mounted) return;
                              setState(() => _exportingIds.remove(s.id));
                              _toast(msg, error: !ok);
                            },
                          ),
                        const SizedBox(height: 10),
                        AppleButton(
                          label: 'Open Player View',
                          icon: AMIcon.live,
                          color: p.fill,
                          textColor: p.text,
                          expand: true,
                          onTap: () {
                            _sfx('click');
                            setState(() {
                              _moreTarget = null;
                              _expandedId = s.id;
                            });
                          },
                        ),
                        const SizedBox(height: 10),
                        AppleButton(
                          label: 'Remove',
                          icon: AMIcon.trash,
                          color: p.accentSoft,
                          textColor: p.accent,
                          expand: true,
                          onTap: () {
                            setState(() {
                              _moreTarget = null;
                              _deleteTarget = s;
                            });
                          },
                        ),
                      ],
                    );
                  },
                ),
              ),
            ),

          if (_showMovie)
            Positioned.fill(
              child: ProtocolMovieSheet(
                onClose: () {
                  _sfx('click');
                  setState(() => _showMovie = false);
                },
              ),
            ),

          if (_deleteTarget != null)
            Positioned.fill(
              child: AppleModalSheet(
                onDismiss: () => setState(() => _deleteTarget = null),
                child: Builder(
                  builder: (_) {
                    final t = _deleteTarget!;
                    return Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text('Remove or Delete?', style: musicStyle(color: p.text, size: 21, weight: FontWeight.w800)),
                        const SizedBox(height: 6),
                        Text('“${t.name}”\n• Remove keeps the downloaded files safely on your phone.\n• Delete permanently erases both the torrent and source files.', style: musicStyle(color: p.textSecondary, size: 13.5, height: 1.38)),
                        const SizedBox(height: 16),
                        AppleButton(
                          label: 'Delete Torrent & Files',
                          icon: AMIcon.trash,
                          color: p.accent,
                          expand: true,
                          onTap: () async {
                            _sfx('toggle');
                            setState(() {
                              _deleteTarget = null;
                              if (_expandedId == t.id) _expandedId = null;
                            });
                            await EngineBridge.remove(t.id, deleteFiles: true);
                            _toast('Deleted torrent & files');
                            await _poll();
                          },
                        ),
                        const SizedBox(height: 10),
                        AppleButton(
                          label: 'Remove from App Only (Keep Files)',
                          color: p.fill,
                          textColor: p.text,
                          expand: true,
                          onTap: () async {
                            _sfx('toggle');
                            setState(() {
                              _deleteTarget = null;
                              if (_expandedId == t.id) _expandedId = null;
                            });
                            await EngineBridge.remove(t.id, deleteFiles: false);
                            _toast('Removed from app (files kept)');
                            await _poll();
                          },
                        ),
                      ],
                    );
                  },
                ),
              ),
            ),

        ],
      ),
    );
  }

  /// Minimal pure `#000000` in-app UI Off Mode: no gradients, blurs, or charts —
  /// only ongoing downloads, time remaining, Pause/Resume, Cancel, and Back to Normal Mode.
  Widget _buildUiOffScreen() {
    final active = _snapshot.sessions.where((s) => !s.finished).toList();
    return ColoredBox(
      color: const Color(0xFF000000),
      child: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(22),
          child: Column(
            children: [
              const SizedBox(height: 12),
              Text(
                'UI OFF MODE · MINIMAL RENDERING',
                style: musicStyle(color: const Color(0xFF6E6E73), size: 11, weight: FontWeight.w800, tracking: 1.0),
              ),
              const SizedBox(height: 6),
              Text(
                '${_snapshot.totalDownloadMbps.toStringAsFixed(1)} MB/s',
                style: musicStyle(color: const Color(0xFFFFFFFF), size: 44, weight: FontWeight.w800, tracking: -1.5, tabular: true),
              ),
              const SizedBox(height: 4),
              Text(
                'Charts, animations, and blurs are paused.',
                style: musicStyle(color: const Color(0xFF8E8E93), size: 12.5),
              ),
              const SizedBox(height: 20),
              Expanded(
                child: active.isEmpty
                    ? Center(
                        child: Text(
                          'No active downloads.',
                          style: musicStyle(color: const Color(0xFF8E8E93), size: 14),
                        ),
                      )
                    : ListView.separated(
                        itemCount: active.length,
                        separatorBuilder: (_, _) => const SizedBox(height: 12),
                        itemBuilder: (_, i) {
                          final s = active[i];
                          final frac = (s.progressPct / 100.0).clamp(0.0, 1.0);
                          return Container(
                            padding: const EdgeInsets.all(14),
                            decoration: BoxDecoration(
                              color: const Color(0xFF111113),
                              borderRadius: BorderRadius.circular(14),
                              border: Border.all(color: const Color(0xFF262629)),
                            ),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Row(
                                  children: [
                                    Expanded(
                                      child: Text(
                                        s.name,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: musicStyle(color: const Color(0xFFFFFFFF), size: 14, weight: FontWeight.w700),
                                      ),
                                    ),
                                    const SizedBox(width: 8),
                                    Text(
                                      '${s.progressPct.toStringAsFixed(1)}%',
                                      style: musicStyle(color: const Color(0xFFFA2D48), size: 13.5, weight: FontWeight.w800, tabular: true),
                                    ),
                                  ],
                                ),
                                const SizedBox(height: 8),
                                LayoutBuilder(
                                  builder: (_, c) => Container(
                                    height: 4,
                                    width: c.maxWidth,
                                    color: const Color(0xFF262629),
                                    alignment: Alignment.centerLeft,
                                    child: Container(
                                      height: 4,
                                      width: c.maxWidth * frac,
                                      color: const Color(0xFFFA2D48),
                                    ),
                                  ),
                                ),
                                const SizedBox(height: 8),
                                Text(
                                  '${s.downloadMbps.toStringAsFixed(1)} MB/s · ${fmtElapsed(s.elapsedSecs)} elapsed · ${fmtEta(s.etaSecs, finished: false, paused: s.isPaused)}',
                                  style: musicStyle(color: const Color(0xFFA1A1A6), size: 12, tabular: true),
                                ),
                                const SizedBox(height: 10),
                                Row(
                                  children: [
                                    Expanded(
                                      child: AppleButton(
                                        label: s.isPaused ? 'Resume' : 'Pause',
                                        color: const Color(0xFF242426),
                                        expand: true,
                                        onTap: () async {
                                          _sfx('toggle');
                                          if (s.isPaused) {
                                            await EngineBridge.resume(s.id);
                                          } else {
                                            await EngineBridge.pause(s.id);
                                          }
                                          await _poll();
                                        },
                                      ),
                                    ),
                                    const SizedBox(width: 8),
                                    Expanded(
                                      child: AppleButton(
                                        label: 'Cancel',
                                        color: const Color(0x33FA2D48),
                                        textColor: const Color(0xFFFA2D48),
                                        expand: true,
                                        onTap: () async {
                                          _sfx('toggle');
                                          await EngineBridge.remove(s.id, deleteFiles: true);
                                          await _poll();
                                        },
                                      ),
                                    ),
                                  ],
                                ),
                              ],
                            ),
                          );
                        },
                      ),
              ),
              const SizedBox(height: 14),
              AppleButton(
                label: 'Back to Normal Mode',
                color: const Color(0xFFFFFFFF),
                textColor: const Color(0xFF000000),
                expand: true,
                onTap: _exitUiOff,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
