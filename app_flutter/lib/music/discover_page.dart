import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

class DiscoverItem {
  final String id;
  final String title;
  final String subtitle;
  final String category;
  final String? torrentUrl;
  final String? magnetUri;
  final String? infoHash;
  final int seeders;
  final int leechers;
  final String sizeLabel;
  final int downloads;
  final String source;

  const DiscoverItem({
    required this.id,
    required this.title,
    required this.subtitle,
    required this.category,
    this.torrentUrl,
    this.magnetUri,
    this.infoHash,
    this.seeders = 0,
    this.leechers = 0,
    this.sizeLabel = '',
    this.downloads = 0,
    this.source = '',
  });
}

/// Curated legal open-source & public-domain catalog (instant offline/fallback browsing).
const _curatedCatalog = <DiscoverItem>[
  DiscoverItem(
    id: 'BigBuckBunny_328',
    title: 'Big Buck Bunny (Blender)',
    subtitle: 'Open-source animated short film · Creative Commons',
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/BigBuckBunny_328/BigBuckBunny_328_archive.torrent',
    sizeLabel: 'Archive',
    source: 'curated',
  ),
  DiscoverItem(
    id: 'Sintel',
    title: 'Sintel (Blender Open Movie)',
    subtitle: 'Open-source fantasy short · Creative Commons BY 3.0',
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/Sintel/Sintel_archive.torrent',
    sizeLabel: 'Archive',
    source: 'curated',
  ),
  DiscoverItem(
    id: 'TearsOfSteel',
    title: 'Tears of Steel (Blender)',
    subtitle: 'Open-source sci-fi short · Creative Commons BY 3.0',
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/TearsOfSteel/TearsOfSteel_archive.torrent',
    sizeLabel: 'Archive',
    source: 'curated',
  ),
  DiscoverItem(
    id: 'ElephantsDream',
    title: 'Elephants Dream (Blender)',
    subtitle: 'First open-source movie · Creative Commons BY',
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/ElephantsDream/ElephantsDream_archive.torrent',
    sizeLabel: 'Archive',
    source: 'curated',
  ),
  DiscoverItem(
    id: 'ubuntu-24.04.2-desktop-amd64.iso',
    title: 'Ubuntu 24.04.2 LTS Desktop',
    subtitle: 'Official Canonical Linux ISO (amd64)',
    category: 'Linux ISOs',
    torrentUrl: 'https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso.torrent',
    sizeLabel: '5.9 GB',
    source: 'curated',
  ),
  DiscoverItem(
    id: 'debian-12.9.0-amd64-netinst.iso',
    title: 'Debian 12.9 Netinst',
    subtitle: 'Official Debian stable Linux installer',
    category: 'Linux ISOs',
    torrentUrl: 'https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/debian-12.9.0-amd64-netinst.iso.torrent',
    sizeLabel: '631 MB',
    source: 'curated',
  ),
];

String _fmtBytes(int? bytes) {
  if (bytes == null || bytes <= 0) return '';
  if (bytes >= 1024 * 1024 * 1024) return '${(bytes / (1024 * 1024 * 1024)).toStringAsFixed(1)} GB';
  if (bytes >= 1024 * 1024) return '${(bytes / (1024 * 1024)).toStringAsFixed(0)} MB';
  return '${(bytes / 1024).toStringAsFixed(0)} KB';
}

/// Multi-source search service. Replace _backendBase with your Vercel domain.
class TorrentSearchService {
  static const String _backendBase = 'https://torrentapi-nine.vercel.app/';

  final HttpClient _client = HttpClient()..connectionTimeout = const Duration(seconds: 15);

  Future<List<DiscoverItem>> search(String query) async {
    final results = await Future.wait([
      _searchUnified(query).catchError((_) => <DiscoverItem>[]),
      _searchInternetArchive(query).catchError((_) => <DiscoverItem>[]),
    ]);

    final flat = results.expand((r) => r).toList();
    final byHash = <String, DiscoverItem>{};

    for (final item in flat) {
      final key = item.infoHash ?? item.id;
      if (!byHash.containsKey(key) || item.seeders > byHash[key]!.seeders) {
        byHash[key] = item;
      }
    }

    final merged = byHash.values.toList()
      ..sort((a, b) => b.seeders.compareTo(a.seeders));
    return merged;
  }

  /// Calls the unified backend. Parameter name is `query` (not `q`).
  Future<List<DiscoverItem>> _searchUnified(String query) async {
    final uri = Uri.parse(
      '$_backendBase/api/v1/search?site=1337x,nyaasi,yts&query=${Uri.encodeComponent(query)}&limit=20',
    );
    final req = await _client.getUrl(uri);
    req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/1.0');
    final res = await req.close().timeout(const Duration(seconds: 20));
    if (res.statusCode != 200) return [];

    final body = await res.transform(utf8.decoder).join();
    final decoded = jsonDecode(body) as Map<String, dynamic>;
    final List<dynamic> data = decoded['data'] ?? [];

    return data.map((d) {
      final seeders = (d['seeders'] as num?)?.toInt() ?? 0;
      final leechers = (d['leechers'] as num?)?.toInt() ?? 0;
      final sizeBytes = (d['size_bytes'] as num?)?.toInt() ?? 0;
      final foundOn = (d['found_on'] as List?)?.join(', ') ?? '';

      return DiscoverItem(
        id: 'tap_${d['hash'] ?? d['name']}',
        title: d['name']?.toString() ?? '',
        subtitle: '$foundOn · $seeders seeders · $leechers leechers',
        category: 'Torrent',
        magnetUri: d['magnet']?.toString(),
        infoHash: d['hash']?.toString(),
        seeders: seeders,
        leechers: leechers,
        sizeLabel: _fmtBytes(sizeBytes),
        source: 'unified',
      );
    }).toList();
  }

  /// Existing Internet Archive adapter, kept as a legal fallback source.
  Future<List<DiscoverItem>> _searchInternetArchive(String query) async {
    final safeQ = query.replaceAll('"', '').replaceAll("'", '');
    if (safeQ.isEmpty) return [];
    final apiQuery =
        '($safeQ) AND (collection:opensource_movies OR collection:opensource_audio OR collection:opensource_software OR collection:publicdomain) AND format:"Archive BitTorrent"';
    final uri = Uri.https('archive.org', '/advancedsearch.php', {
      'q': apiQuery,
      'fl[]': ['identifier', 'title', 'description', 'downloads', 'item_size', 'mediatype'],
      'rows': '20',
      'sort[]': 'downloads desc',
      'output': 'json',
    });
    final req = await _client.getUrl(uri);
    req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/1.0');
    final res = await req.close().timeout(const Duration(seconds: 12));
    if (res.statusCode != 200) return [];

    final body = await res.transform(utf8.decoder).join();
    final decoded = jsonDecode(body) as Map<String, dynamic>;
    final docs = ((decoded['response'] as Map<String, dynamic>?)?['docs'] as List<dynamic>?) ?? const [];

    final items = <DiscoverItem>[];
    for (final d in docs) {
      if (d is! Map<String, dynamic>) continue;
      final id = (d['identifier'] as String?)?.trim() ?? '';
      if (id.isEmpty) continue;
      final title = (d['title'] is List ? (d['title'] as List).firstOrNull?.toString() : d['title']?.toString()) ?? id;
      final descRaw = d['description'] is List ? (d['description'] as List).firstOrNull?.toString() : d['description']?.toString();
      final desc = (descRaw ?? 'Public-domain / open-license archive item').replaceAll(RegExp(r'<[^>]*>'), '').trim();
      final sizeBytes = d['item_size'] is num ? (d['item_size'] as num).toInt() : null;
      final dlCount = d['downloads'] is num ? (d['downloads'] as num).toInt() : 0;
      final media = (d['mediatype'] as String?) ?? 'Open Archive';
      items.add(DiscoverItem(
        id: id,
        title: title,
        subtitle: desc.length > 96 ? '${desc.substring(0, 96)}…' : desc,
        category: media,
        torrentUrl: 'https://archive.org/download/$id/${id}_archive.torrent',
        sizeLabel: _fmtBytes(sizeBytes),
        downloads: dlCount,
        source: 'archive',
      ));
    }
    return items;
  }
}

class DiscoverPage extends StatefulWidget {
  final bool isDark;
  final VoidCallback onToggleTheme;
  final ValueChanged<String> onAdded;
  final ValueChanged<String> onError;

  const DiscoverPage({
    super.key,
    required this.isDark,
    required this.onToggleTheme,
    required this.onAdded,
    required this.onError,
  });

  @override
  State<DiscoverPage> createState() => _DiscoverPageState();
}

class _DiscoverPageState extends State<DiscoverPage> {
  final TextEditingController _queryCtrl = TextEditingController();
  final FocusNode _queryFocus = FocusNode();
  bool _searching = false;
  String? _searchError;
  String _activeCategory = 'All';
  List<DiscoverItem> _results = const [];
  final Set<String> _downloadingIds = {};

  static const _categories = ['All', 'Open Movies', 'Linux ISOs', 'Audio', 'Software'];

  @override
  void initState() {
    super.initState();
    _queryFocus.addListener(() {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _queryCtrl.dispose();
    _queryFocus.dispose();
    super.dispose();
  }

  Future<void> _search(String rawQuery) async {
    final q = rawQuery.trim();
    if (q.isEmpty) {
      setState(() {
        _results = const [];
        _searchError = null;
      });
      return;
    }
    setState(() {
      _searching = true;
      _searchError = null;
    });

    try {
      final items = await TorrentSearchService().search(q);
      if (!mounted) return;
      setState(() {
        _results = items;
        _searching = false;
        if (items.isEmpty) {
          _searchError = 'No torrents found for "$q".';
        }
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _searching = false;
        _searchError = 'Search failed: $e';
      });
    }
  }

  Future<void> _downloadDirect(DiscoverItem item) async {
    if (_downloadingIds.contains(item.id)) return;
    HapticFeedback.lightImpact();
    setState(() => _downloadingIds.add(item.id));
    try {
      if (item.magnetUri != null && item.magnetUri!.isNotEmpty) {
        final (id, err) = await EngineBridge.addMagnet(item.magnetUri!);
        if (id >= 0) {
          widget.onAdded(item.title);
        } else {
          widget.onError(err.isNotEmpty ? err : 'Could not add magnet');
        }
        return;
      }

      final url = item.torrentUrl;
      if (url == null || url.isEmpty) {
        widget.onError('No .torrent link available for this item.');
        return;
      }

      final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
      try {
        final req = await client.getUrl(Uri.parse(url));
        req.followRedirects = true;
        req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/1.0');
        final res = await req.close().timeout(const Duration(seconds: 15));
        if (res.statusCode != 200) {
          widget.onError('Could not fetch .torrent (HTTP ${res.statusCode})');
          return;
        }
        final builder = BytesBuilder(copy: false);
        var total = 0;
        await for (final chunk in res) {
          total += chunk.length;
          if (total > 16 * 1024 * 1024) {
            widget.onError('.torrent file exceeded 16 MB limit.');
            return;
          }
          builder.add(chunk);
        }
        final bytes = builder.takeBytes();
        if (bytes.isEmpty) {
          widget.onError('Downloaded .torrent file was empty.');
          return;
        }
        final (id, err) = await EngineBridge.addTorrentBytes(bytes);
        if (id >= 0) {
          widget.onAdded(item.title);
        } else {
          widget.onError(err.isNotEmpty ? err : 'Could not start download');
        }
      } finally {
        client.close(force: true);
      }
    } catch (e) {
      widget.onError('Direct download failed: $e');
    } finally {
      if (mounted) setState(() => _downloadingIds.remove(item.id));
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final showingCurated = _queryCtrl.text.trim().isEmpty && _results.isEmpty;
    final items = showingCurated
        ? _curatedCatalog.where((i) => _activeCategory == 'All' || i.category == _activeCategory).toList()
        : _results;

    return SafeArea(
      bottom: false,
      child: ListView(
        padding: const EdgeInsets.only(bottom: 160),
        children: [
          AppleLargeHeader(
            title: 'Discover',
            isDark: widget.isDark,
            onToggleTheme: widget.onToggleTheme,
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 0, 20, 12),
            child: Text(
              'Search open torrents and download straight into RawTorrent.',
              style: musicStyle(color: p.textSecondary, size: 13, height: 1.3),
            ),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () {
                _queryFocus.requestFocus();
                SystemChannels.textInput.invokeMethod('TextInput.show');
              },
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                decoration: BoxDecoration(
                  color: p.isDark ? p.card : p.groupedBg,
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(
                    color: _queryFocus.hasFocus ? p.accent : p.hairline,
                    width: _queryFocus.hasFocus ? 1.5 : 1.0,
                  ),
                ),
                child: Row(
                  children: [
                    AMGlyph(AMIcon.search, size: 18, color: p.textSecondary),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Stack(
                        alignment: Alignment.centerLeft,
                        children: [
                          if (_queryCtrl.text.isEmpty)
                            IgnorePointer(
                              child: Text(
                                'Search torrents…',
                                style: musicStyle(color: p.textTertiary, size: 15, weight: FontWeight.w500),
                              ),
                            ),
                          EditableText(
                            controller: _queryCtrl,
                            focusNode: _queryFocus,
                            style: musicStyle(color: p.text, size: 15, weight: FontWeight.w500),
                            cursorColor: p.accent,
                            backgroundCursorColor: p.fill,
                            showCursor: true,
                            enableInteractiveSelection: true,
                            autocorrect: false,
                            textInputAction: TextInputAction.search,
                            onChanged: (_) => setState(() {}),
                            onSubmitted: _search,
                          ),
                        ],
                      ),
                    ),
                    if (_queryCtrl.text.isNotEmpty)
                      GestureDetector(
                        onTap: () {
                          _queryCtrl.clear();
                          setState(() {
                            _results = const [];
                            _searchError = null;
                          });
                          _queryFocus.requestFocus();
                        },
                        child: Padding(
                          padding: const EdgeInsets.only(right: 8),
                          child: AMGlyph(AMIcon.close, size: 16, color: p.textSecondary),
                        ),
                      ),
                    GestureDetector(
                      onTap: () {
                        _queryFocus.unfocus();
                        _search(_queryCtrl.text);
                      },
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                        decoration: BoxDecoration(color: p.accent, borderRadius: BorderRadius.circular(999)),
                        child: Text(
                          _searching ? '…' : 'Search',
                          style: musicStyle(color: const Color(0xFFFFFFFF), size: 12.5, weight: FontWeight.w700),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: 12),
          SizedBox(
            height: 34,
            child: ListView.separated(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 20),
              itemCount: _categories.length,
              separatorBuilder: (_, _) => const SizedBox(width: 8),
              itemBuilder: (_, i) {
                final c = _categories[i];
                final sel = c == _activeCategory;
                return GestureDetector(
                  onTap: () {
                    HapticFeedback.selectionClick();
                    setState(() => _activeCategory = c);
                    if (_queryCtrl.text.trim().isNotEmpty) {
                      _search(_queryCtrl.text);
                    }
                  },
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: sel ? p.accent : (p.isDark ? p.card : p.groupedBg),
                      borderRadius: BorderRadius.circular(999),
                    ),
                    child: Text(
                      c,
                      style: musicStyle(
                        color: sel ? const Color(0xFFFFFFFF) : p.text,
                        size: 12.5,
                        weight: FontWeight.w700,
                      ),
                    ),
                  ),
                );
              },
            ),
          ),
          const SizedBox(height: 18),
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 0, 20, 10),
            child: Text(
              showingCurated ? 'Featured Open-Source' : 'Search Results',
              style: musicStyle(color: p.text, size: 20, weight: FontWeight.w800, tracking: -0.4),
            ),
          ),
          if (_searchError != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 0, 20, 12),
              child: Container(
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: p.isDark ? p.card : p.groupedBg,
                  borderRadius: BorderRadius.circular(14),
                ),
                child: Text(_searchError!, style: musicStyle(color: p.textSecondary, size: 13)),
              ),
            ),
          if (_searching)
            Padding(
              padding: const EdgeInsets.all(24),
              child: Center(
                child: Text('Searching…', style: musicStyle(color: p.textSecondary, size: 14)),
              ),
            )
          else
            for (final item in items)
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 0, 20, 10),
                child: Container(
                  padding: const EdgeInsets.all(14),
                  decoration: BoxDecoration(
                    color: p.isDark ? p.card : p.groupedBg,
                    borderRadius: BorderRadius.circular(16),
                  ),
                  child: Row(
                    children: [
                      Container(
                        width: 48,
                        height: 48,
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(12),
                          gradient: LinearGradient(
                            begin: Alignment.topLeft,
                            end: Alignment.bottomRight,
                            colors: artworkGradientFor(item.title),
                          ),
                        ),
                        alignment: Alignment.center,
                        child: const AMGlyph(AMIcon.download, size: 20, color: Color(0xFFFFFFFF)),
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              item.title,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: musicStyle(color: p.text, size: 14.5, weight: FontWeight.w700),
                            ),
                            const SizedBox(height: 2),
                            Text(
                              item.subtitle,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: musicStyle(color: p.textSecondary, size: 12, height: 1.25),
                            ),
                            const SizedBox(height: 4),
                            Text(
                              [
                                item.category,
                                if (item.sizeLabel.isNotEmpty) item.sizeLabel,
                                if (item.downloads > 0) '${item.downloads} downloads',
                                if (item.seeders > 0) '${item.seeders} seeders',
                                if (item.source.isNotEmpty) item.source,
                              ].join(' · '),
                              style: musicStyle(color: p.textTertiary, size: 11, weight: FontWeight.w600),
                            ),
                          ],
                        ),
                      ),
                      const SizedBox(width: 10),
                      GestureDetector(
                        onTap: () => _downloadDirect(item),
                        child: Container(
                          padding: const EdgeInsets.symmetric(horizontal: 13, vertical: 8),
                          decoration: BoxDecoration(
                            color: _downloadingIds.contains(item.id) ? p.fill : p.accent,
                            borderRadius: BorderRadius.circular(999),
                          ),
                          child: Text(
                            _downloadingIds.contains(item.id) ? 'Adding…' : 'Get',
                            style: musicStyle(
                              color: _downloadingIds.contains(item.id) ? p.textSecondary : const Color(0xFFFFFFFF),
                              size: 12.5,
                              weight: FontWeight.w800,
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
        ],
      ),
    );
  }
}