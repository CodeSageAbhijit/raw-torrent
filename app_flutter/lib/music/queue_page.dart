import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

class QueuePage extends StatefulWidget {
  final SnapshotModel snapshot;
  final bool isDark;
  final VoidCallback onToggleTheme;
  final VoidCallback onAddTap;
  final VoidCallback onPauseAll;
  final VoidCallback onResumeAll;
  final ValueChanged<SessionModel> onOpenPlayer;
  final ValueChanged<SessionModel> onMore;

  const QueuePage({
    super.key,
    required this.snapshot,
    required this.isDark,
    required this.onToggleTheme,
    required this.onAddTap,
    required this.onPauseAll,
    required this.onResumeAll,
    required this.onOpenPlayer,
    required this.onMore,
  });

  @override
  State<QueuePage> createState() => _QueuePageState();
}

class _QueuePageState extends State<QueuePage> {
  final TextEditingController _search = TextEditingController();
  int _filter = 0; // 0=All, 1=Active, 2=Paused, 3=Finished

  @override
  void initState() {
    super.initState();
    _search.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final query = _search.text.trim().toLowerCase();
    final filtered = widget.snapshot.sessions.where((s) {
      if (query.isNotEmpty && !s.name.toLowerCase().contains(query)) return false;
      return switch (_filter) {
        1 => !s.finished && !s.isPaused,
        2 => s.isPaused,
        3 => s.finished,
        _ => true,
      };
    }).toList();

    return SafeArea(
      bottom: false,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          AppleLargeHeader(
            title: 'Downloads',
            isDark: widget.isDark,
            onToggleTheme: widget.onToggleTheme,
            trailing: GestureDetector(
              onTap: () {
                HapticFeedback.lightImpact();
                widget.onAddTap();
              },
              child: Container(
                width: 36,
                height: 36,
                alignment: Alignment.center,
                decoration: BoxDecoration(color: p.accent, shape: BoxShape.circle),
                child: const AMGlyph(AMIcon.plus, size: 17, color: Color(0xFFFFFFFF), strokeWidth: 2.5),
              ),
            ),
          ),

          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: AppleInputBar(controller: _search, placeholder: 'Find a download', icon: AMIcon.search),
          ),
          const SizedBox(height: 12),

          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Row(
              children: [
                Expanded(
                  child: SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    child: Row(
                      children: List.generate(4, (i) {
                        const labels = ['All', 'Active', 'Paused', 'Done'];
                        final sel = _filter == i;
                        return GestureDetector(
                          onTap: () {
                            HapticFeedback.selectionClick();
                            setState(() => _filter = i);
                          },
                          child: Container(
                            margin: const EdgeInsets.only(right: 8),
                            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 7),
                            decoration: BoxDecoration(
                              color: sel ? p.accent : p.fill,
                              borderRadius: BorderRadius.circular(999),
                            ),
                            child: Text(
                              labels[i],
                              style: musicStyle(
                                color: sel ? const Color(0xFFFFFFFF) : p.text,
                                size: 13,
                                weight: FontWeight.w600,
                              ),
                            ),
                          ),
                        );
                      }),
                    ),
                  ),
                ),
                if (widget.snapshot.sessions.isNotEmpty)
                  GestureDetector(
                    onTap: () {
                      final anyLive = widget.snapshot.sessions.any((s) => !s.finished && !s.isPaused);
                      if (anyLive) {
                        widget.onPauseAll();
                      } else {
                        widget.onResumeAll();
                      }
                    },
                    child: Text(
                      widget.snapshot.sessions.any((s) => !s.finished && !s.isPaused) ? 'Pause All' : 'Resume All',
                      style: musicStyle(color: p.accent, size: 13, weight: FontWeight.w700),
                    ),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 8),

          Expanded(
            child: filtered.isEmpty
                ? Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        AMGlyph(AMIcon.download, size: 42, color: p.textTertiary),
                        const SizedBox(height: 10),
                        Text(
                          widget.snapshot.sessions.isEmpty ? 'No downloads yet' : 'No matching downloads',
                          style: musicStyle(color: p.text, size: 17, weight: FontWeight.w700),
                        ),
                        const SizedBox(height: 4),
                        Text(
                          widget.snapshot.sessions.isEmpty ? 'Tap + to add your first download.' : 'Try a different search or filter.',
                          style: musicStyle(color: p.textSecondary, size: 13.5),
                        ),
                      ],
                    ),
                  )
                : ListView.builder(
                    padding: const EdgeInsets.only(bottom: 160),
                    itemCount: filtered.length,
                    itemBuilder: (_, i) => AppleTrackRow(
                      session: filtered[i],
                      showDivider: i != filtered.length - 1,
                      onTap: () => widget.onOpenPlayer(filtered[i]),
                      onMore: () => widget.onMore(filtered[i]),
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}
