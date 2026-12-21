import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

class PageModes extends StatelessWidget {
  const PageModes(this.r, this.dismiss, {this.embedded = false, super.key});
  final bool embedded;
  final ReadingSession r;
  final VoidCallback dismiss;
  @override
  Widget build(BuildContext context) {
    final selected = r.listening
        ? 1
        : r.focus
        ? 0
        : 2;
    return ReadingModeSelector(
      selected: selected,
      embedded: embedded,
      choose: (i) {
        dismiss();
        if (i == selected) return;
        if (i == 0) r.mode(true);
        if (i == 2) r.mode(false);
        if (i == 1) r.listen();
      },
    );
  }
}

class ReadingModeSelector extends StatefulWidget {
  const ReadingModeSelector({
    required this.selected,
    required this.choose,
    this.embedded = false,
    super.key,
  });
  final bool embedded;
  final int selected;
  final ValueChanged<int> choose;

  @override
  State<ReadingModeSelector> createState() => _SelectorState();
}

class _SelectorState extends State<ReadingModeSelector> {
  int? drag;
  void cancel() {
    if (drag != null) setState(() => drag = null);
  }

  void change(int i) {
    cancel();
    widget.choose(i);
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final words = context.words;
    final tones = Tones.of(context);
    final labels = [
      words.settingsFocus,
      words.settingsListen,
      words.settingsPage,
    ];
    final options = LayoutBuilder(
      builder: (context, box) {
        final width = box.maxWidth / 3;
        final hover = drag ?? widget.selected;
        final reverse = Directionality.of(context) == TextDirection.rtl;
        void preview(double x) {
          final next = ((reverse ? box.maxWidth - x : x) / width).floor().clamp(
            0,
            2,
          );
          if (next != drag) setState(() => drag = next);
        }

        return GestureDetector(
          excludeFromSemantics: true,
          onHorizontalDragStart: (e) => preview(e.localPosition.dx),
          onHorizontalDragUpdate: (e) => preview(e.localPosition.dx),
          onHorizontalDragCancel: cancel,
          onHorizontalDragEnd: (_) {
            if (drag case final index?) change(index);
          },
          child: Listener(
            onPointerCancel: (_) => cancel(),
            child: Stack(
              children: [
                AnimatedPositioned(
                  left: width * (reverse ? 2 - hover : hover),
                  top: widget.embedded ? 1 : 5,
                  duration: MediaQuery.disableAnimationsOf(context)
                      ? Duration.zero
                      : const Duration(milliseconds: 150),
                  curve: Curves.easeOut,
                  child: Container(
                    width: width,
                    height: widget.embedded ? 42 : 34,
                    decoration: BoxDecoration(
                      color: tones.ink.withValues(
                        alpha: tones == Tones.contrast ? 1 : .14,
                      ),
                      borderRadius: BorderRadius.circular(20),
                    ),
                  ),
                ),
                Row(
                  children: [
                    for (final (i, label) in labels.indexed)
                      Expanded(
                        child: Semantics(
                          selected: i == widget.selected,
                          child: Press(
                            label,
                            () => change(i),
                            SizedBox(
                              height: 44,
                              child: Center(
                                child: FittedBox(
                                  fit: BoxFit.scaleDown,
                                  child: text(
                                    label,
                                    widget.embedded ? 16 : 14,
                                    bold: true,
                                    color: i == hover
                                        ? tones == Tones.contrast
                                              ? tones.canvas
                                              : tones.ink
                                        : tones.secondary,
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
              ],
            ),
          ),
        );
      },
    );
    if (widget.embedded) return options;
    return Center(
      heightFactor: 1,
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: d.w < 360
              ? 168
              : d.mobile
              ? 216
              : 258,
        ),
        child: GlassSurface(child: options),
      ),
    );
  }
}
