import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/phone_tab_fold.dart';
import '../ui/wp_glyph.dart';
import 'portrait_dock.dart';

class SideMark extends StatelessWidget {
  const SideMark(this.button, {super.key});
  final DockButton button;

  @override
  Widget build(BuildContext context) => Press(
    button.title,
    button.open,
    Center(child: WpGlyph(button.icon, size: 22, color: Tones.of(context).ink)),
    grow: false,
  );
}

class SideButton extends StatefulWidget {
  const SideButton(this.button, this.dock, {super.key});
  final DockButton? button;
  final Widget Function(double beside, ValueNotifier<double> fold) dock;

  @override
  State<SideButton> createState() => _SideButtonState();
}

class _SideButtonState extends State<SideButton>
    with SingleTickerProviderStateMixin {
  final fold = ValueNotifier<double>(0);
  late DockButton? shown = widget.button;
  late final present = AnimationController(
    vsync: this,
    value: widget.button == null ? 0 : 1,
  );

  @override
  void didUpdateWidget(SideButton old) {
    super.didUpdateWidget(old);
    shown = widget.button ?? shown;
    if ((widget.button == null) == (old.button == null)) return;
    unawaited(
      present.animateTo(
        widget.button == null ? 0 : 1,
        duration: motion(context, 300),
        curve: const Cubic(.32, .72, 0, 1),
      ),
    );
  }

  @override
  void dispose() {
    present.dispose();
    fold.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: Listenable.merge([present, fold]),
    builder: (context, _) {
      final folded = PortraitDock.narrow.transform(fold.value);
      final size = 50 - 2 * folded;
      return Stack(
        clipBehavior: Clip.none,
        children: [
          widget.dock(58 * present.value, fold),
          if (shown case final button? when present.value > .02)
            PositionedDirectional(
              end: PortraitDock.inset * folded,
              bottom: 6 + folded,
              width: size,
              height: size,
              child: Transform.scale(
                scale: present.value,
                child: GlassSurface(child: SideMark(button)),
              ),
            ),
        ],
      );
    },
  );
}
