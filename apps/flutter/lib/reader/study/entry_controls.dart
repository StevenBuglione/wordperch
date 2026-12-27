import 'package:material_ui/material_ui.dart';

import '../../domain/study_entry.dart';
import '../../domain/study_forms.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../i18n/language.dart';

extension EntryLabels on EntryFormat {
  String title(ReaderStrings w) => switch (this) {
    EntryFormat.note => w.studyFormNote,
    EntryFormat.reflection => w.studyFormReflection,
    EntryFormat.flashcard => w.studyFormCard,
  };
  String fieldName(ReaderStrings w) => switch (this) {
    EntryFormat.note => w.studyFieldNameThought,
    EntryFormat.reflection => w.studyFieldNameReason,
    EntryFormat.flashcard => w.studyFieldNameAnswer,
  };
  String hint(ReaderStrings w) => switch (this) {
    EntryFormat.note => w.studyFieldThought,
    EntryFormat.reflection => w.studyFieldReason,
    EntryFormat.flashcard => w.studyFieldAnswer,
  };
}

class EntryControls extends StatelessWidget {
  const EntryControls(this.forms, this.current, this.onChanged, {super.key});
  final StudyForms forms;
  final EntryFormat current;
  final ValueChanged<EntryFormat>? onChanged;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final formats = forms.formats.toList();
    final labels = [for (final f in formats) f.title(context.words)];
    final scale = MediaQuery.textScalerOf(context);
    final style = type(onPhone(context, 13, 14), bold: true);
    return LayoutBuilder(
      builder: (c, size) {
        final scroll = labels.any((s) {
          final measure = TextPainter(
            text: TextSpan(text: s, style: style),
            textScaler: scale,
            textDirection: Directionality.of(c),
          )..layout();
          final wide =
              measure.width + 16 > (size.maxWidth - 8) / formats.length;
          measure.dispose();
          return wide;
        });
        return Material(
          shape: const StadiumBorder(),
          color: tones.control,
          clipBehavior: Clip.antiAlias,
          child: DefaultTabController(
            length: formats.length,
            initialIndex: formats.indexOf(current),
            animationDuration: MediaQuery.disableAnimationsOf(c)
                ? Duration.zero
                : const Duration(milliseconds: 210),
            child: IgnorePointer(
              ignoring: onChanged == null,
              child: TabBar(
                isScrollable: scroll,
                tabAlignment: scroll ? TabAlignment.start : TabAlignment.fill,
                dividerHeight: 0,
                splashBorderRadius: BorderRadius.circular(60),
                overlayColor: WidgetStateProperty.resolveWith(
                  (now) => now.contains(WidgetState.focused)
                      ? Colors.transparent
                      : null,
                ),
                indicatorSize: TabBarIndicatorSize.tab,
                indicatorPadding: const EdgeInsets.all(4),
                indicator: ShapeDecoration(
                  shape: const StadiumBorder(),
                  color: tones.control,
                ),
                labelPadding: EdgeInsets.symmetric(
                  horizontal: scroll && scale.scale(14) > 24 ? 4 : 6,
                ),
                labelStyle: style,
                labelColor: tones.ink,
                unselectedLabelColor: tones.secondary,
                onTap: (i) => onChanged?.call(formats[i]),
                tabs: [for (final s in labels) _Choice(s, fill: !scroll)],
              ),
            ),
          ),
        );
      },
    );
  }
}

class _Choice extends StatelessWidget {
  const _Choice(this.name, {required this.fill});
  final String name;
  final bool fill;

  @override
  Widget build(BuildContext context) {
    final lit =
        Focus.of(context).hasPrimaryFocus &&
        FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
    return SizedBox(
      width: fill ? double.infinity : null,
      child: DecoratedBox(
        decoration: ShapeDecoration(
          shape: StadiumBorder(
            side: lit
                ? BorderSide(color: Tones.of(context).accent, width: 2)
                : BorderSide.none,
          ),
        ),
        child: Tab(text: name, height: 44),
      ),
    );
  }
}
