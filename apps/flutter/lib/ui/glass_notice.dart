import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'motion.dart';
import 'tones.dart';
import 'typography.dart';

final _active = Expando<OverlayEntry>();

void showGlassNotice(BuildContext context, String label) {
  final overlay = Overlay.of(context);
  final tone = Tones.of(
    context,
  ).forPhone(increasedContrast: MediaQuery.highContrastOf(context));
  final isLong =
      label.length > 66 || MediaQuery.accessibleNavigationOf(context);
  final route = ModalRoute.of(context);
  final previous = _active[overlay];
  previous?.remove();
  previous?.dispose();
  late final OverlayEntry entry;
  void close() {
    if (_active[overlay] != entry) return;
    _active[overlay] = null;
    if (overlay.mounted) entry.remove();
    entry.dispose();
  }

  entry = OverlayEntry(
    builder: (_) =>
        ToneScope(tone, child: _Notice(label, isLong, route, close)),
  );
  _active[overlay] = entry;
  overlay.insert(entry);
}

class _Notice extends StatefulWidget {
  const _Notice(this.label, this.isLong, this.route, this.close);
  final String label;
  final bool isLong;
  final ModalRoute<Object?>? route;
  final VoidCallback close;
  @override
  State<_Notice> createState() => _NoticeState();
}

class _NoticeState extends State<_Notice> with SingleTickerProviderStateMixin {
  late final fade = AnimationController(vsync: this);
  Timer? timer;

  @override
  void initState() {
    super.initState();
    timer = Timer(Duration(seconds: widget.isLong ? 7 : 3), () {
      unawaited(fade.reverse().whenComplete(widget.close));
    });
    widget.route?.secondaryAnimation?.addStatusListener(leave);
    widget.route?.animation?.addStatusListener(leave);
  }

  void leave(AnimationStatus status) {
    if (widget.route?.isCurrent == false) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) widget.close();
      });
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    fade.duration = motion(context, 180);
    if (fade.isDismissed) fade.forward();
  }

  @override
  void dispose() {
    timer?.cancel();
    widget.route?.secondaryAnimation?.removeStatusListener(leave);
    widget.route?.animation?.removeStatusListener(leave);
    fade.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Positioned(
    top: MediaQuery.viewPaddingOf(context).top + 64,
    left: 18,
    right: 18,
    child: IgnorePointer(
      child: Align(
        alignment: Alignment.topCenter,
        child: FadeTransition(
          opacity: fade,
          child: Semantics(
            liveRegion: true,
            child: Material(
              type: MaterialType.transparency,
              child: GlassSurface(
                radius: 24,
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 18,
                    vertical: 13,
                  ),
                  child: text(
                    widget.label,
                    16,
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
  );
}
