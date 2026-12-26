import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../tones.dart';
import '../typography.dart';
import 'glass.dart';

({OverlayState over, OverlayEntry entry})? _standing;

void _takeAway(OverlayEntry entry) {
  final standing = _standing;
  if (standing == null || standing.entry != entry) return;
  _standing = null;
  if (standing.over.mounted) entry.remove();
  entry.dispose();
}

void showCouchNotice(BuildContext context, String label) {
  if (_standing case final before?) _takeAway(before.entry);
  final over = Overlay.of(context, rootOverlay: true);
  final tone = Tones.of(context) == Tones.contrast
      ? Tones.contrast
      : Tones.couch;
  late final OverlayEntry entry;
  entry = OverlayEntry(
    builder: (_) =>
        ToneScope(tone, child: CouchNotice(label, () => _takeAway(entry))),
  );
  _standing = (over: over, entry: entry);
  over.insert(entry);
}

class CouchNotice extends StatefulWidget {
  const CouchNotice(this.label, this.gone, {super.key});
  final String label;
  final VoidCallback gone;

  static const lasts = Duration(seconds: 5);

  @override
  State<CouchNotice> createState() => _CouchNoticeState();
}

class _CouchNoticeState extends State<CouchNotice>
    with SingleTickerProviderStateMixin {
  late final _shown = AnimationController(vsync: this);
  late final _leave = Timer(
    CouchNotice.lasts,
    () => unawaited(_shown.reverse().whenComplete(widget.gone)),
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _shown.duration = motion(context, 240);
    if (_shown.isDismissed && _leave.isActive) _shown.forward();
  }

  @override
  void dispose() {
    _leave.cancel();
    _shown.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Positioned(
    top: 40,
    left: 56,
    right: 56,
    child: IgnorePointer(
      child: Center(
        child: FadeTransition(
          opacity: _shown,
          child: Semantics(
            liveRegion: true,
            child: CouchGlass(
              radius: 36,
              child: Material(
                type: MaterialType.transparency,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 1100),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 34,
                      vertical: 18,
                    ),
                    child: text(
                      widget.label,
                      28,
                      weight: FontWeight.w500,
                      align: TextAlign.center,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
