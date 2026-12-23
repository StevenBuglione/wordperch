import 'package:material_ui/material_ui.dart';

import '../../domain/thinking.dart';
import 'line.dart';
import 'trail.dart';

const thinkingOpens = Cubic(.32, .72, 0, 1);

class ThinkingLead extends StatefulWidget {
  const ThinkingLead(
    this.thinking, {
    required this.open,
    required this.toggle,
    this.instead,
    this.chapter,
    super.key,
  });
  final Thinking thinking;
  final bool open;
  final VoidCallback toggle;
  final String? instead;
  final int? chapter;

  @override
  State<ThinkingLead> createState() => _ThinkingLeadState();
}

class _ThinkingLeadState extends State<ThinkingLead>
    with SingleTickerProviderStateMixin {
  late final unfold = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 420),
    reverseDuration: const Duration(milliseconds: 340),
    value: _open ? 1 : 0,
  );
  late final height = CurvedAnimation(
    parent: unfold,
    curve: thinkingOpens,
    reverseCurve: thinkingOpens.flipped,
  );

  bool get _open => widget.open && !widget.thinking.empty;

  @override
  void didUpdateWidget(ThinkingLead old) {
    super.didUpdateWidget(old);
    if (MediaQuery.disableAnimationsOf(context)) {
      unfold.value = _open ? 1 : 0;
    } else if (_open) {
      unfold.forward().ignore();
    } else {
      unfold.reverse().ignore();
    }
  }

  @override
  void dispose() {
    height.dispose();
    unfold.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      ThinkingLine(
        widget.thinking,
        open: _open,
        toggle: widget.toggle,
        instead: widget.instead,
      ),
      AnimatedBuilder(
        animation: unfold,
        builder: (context, _) => unfold.isDismissed
            ? const SizedBox.shrink()
            : SizeTransition(
                sizeFactor: height,
                alignment: Alignment.topCenter,
                child: FadeTransition(
                  opacity: height,
                  child: ExcludeSemantics(
                    excluding: !_open,
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      excludeFromSemantics: true,
                      onTap: widget.toggle,
                      child: Padding(
                        padding: const EdgeInsets.only(top: 4, bottom: 22),
                        child: ThinkingTrail(
                          widget.thinking,
                          chapter: widget.chapter,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
      ),
    ],
  );
}
