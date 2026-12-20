import 'package:flutter/material.dart';

import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/reading_tray.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'settings/phone_rows.dart';
import 'settings/route.dart';

class PhoneLayout extends StatelessWidget {
  const PhoneLayout({
    required this.preview,
    required this.background,
    required this.ink,
    required this.children,
    super.key,
  });

  final Widget preview;
  final Color background, ink;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final body = SingleChildScrollView(
      padding: EdgeInsets.fromLTRB(
        16,
        10,
        16,
        MediaQuery.paddingOf(context).bottom + 12,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: children,
      ),
    );
    return Padding(
      padding: const EdgeInsets.only(top: 8),
      child: Material(
        color: preferenceBackground(context, sheet: true),
        clipBehavior: Clip.antiAlias,
        borderRadius: const BorderRadius.vertical(top: Radius.circular(34)),
        child: LayoutBuilder(
          builder: (context, size) {
            final sampleHeight = (size.maxHeight * .28).clamp(72.0, 224.0);
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _LayoutHeader(ink, background),
                if (size.maxHeight > 380)
                  _PaperSample(ink, background, sampleHeight, preview),
                Expanded(child: body),
              ],
            );
          },
        ),
      ),
    );
  }
}

class _LayoutHeader extends StatelessWidget {
  const _LayoutHeader(this.ink, this.background);
  final Color ink, background;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final light =
        ThemeData.estimateBrightnessForColor(background) == Brightness.light;
    final dark = Tones.of(context) == Tones.contrast
        ? Tones.contrast
        : Tones.phoneDark;
    return ToneScope(
      light ? Tones.paper : dark,
      child: Container(
        color: background,
        padding: const EdgeInsets.all(16),
        child: Row(
          spacing: 8,
          children: [
            circle(
              w.commonBack,
              Icons.arrow_back_ios_new,
              () => Navigator.pop(context),
            ),
            Expanded(
              child: Semantics(
                header: true,
                child: text(
                  w.clientPageLayout,
                  20,
                  color: ink,
                  bold: true,
                  tracking: -.4,
                  lines: 2,
                  align: TextAlign.center,
                ),
              ),
            ),
            circle(
              w.commonDone,
              Icons.check,
              () => Navigator.pop(context, true),
              primary: true,
            ),
          ],
        ),
      ),
    );
  }
}

class _PaperSample extends StatelessWidget {
  const _PaperSample(this.ink, this.background, this.height, this.preview);
  final Color ink, background;
  final double height;
  final Widget preview;

  @override
  Widget build(BuildContext context) {
    final fade =
        !AccessScope.opaque(context) &&
        Tones.of(context) != Tones.contrast &&
        !MediaQuery.highContrastOf(context);
    return Container(
      height: height,
      color: background,
      foregroundDecoration: fade
          ? BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                stops: const [.67, .97],
                colors: [background.withValues(alpha: 0), background],
              ),
            )
          : null,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (height >= 175 && MediaQuery.textScalerOf(context).scale(20) <= 26)
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(36, 8, 36, 14),
              child: ExcludeSemantics(
                child: text(context.words.clientAa, 28, bold: true, color: ink),
              ),
            ),
          Expanded(child: preview),
        ],
      ),
    );
  }
}

class LayoutOptions extends StatelessWidget {
  const LayoutOptions(this.title, this.rows, {super.key});
  final String title;
  final List<Widget> rows;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 10),
        child: Semantics(
          header: true,
          child: text(title, 24, bold: true, tracking: -.5),
        ),
      ),
      PhoneGroup(rows, elevated: true),
    ],
  );
}

class LayoutChoice extends StatefulWidget {
  const LayoutChoice(
    this.title,
    this.value,
    this.options,
    this.select, {
    this.typeface = false,
    this.detail,
    super.key,
  });

  final String title, value;
  final Map<String, String> options;
  final ValueChanged<String> select;
  final bool typeface;
  final String? detail;

  @override
  State<LayoutChoice> createState() => _LayoutChoiceState();
}

class _LayoutChoiceState extends State<LayoutChoice> {
  bool expanded = false;
  Future<void> choose() async {
    if (widget.typeface) {
      setState(() => expanded = !expanded);
      return;
    }
    final anchor = context.findRenderObject()! as RenderBox;
    final high = MediaQuery.textScalerOf(context).scale(17) > 24;
    final belowCenter =
        anchor.localToGlobal(Offset.zero).dy >
        MediaQuery.sizeOf(context).height / 2;
    final selected = await showGlassMenu<String>(
      context,
      dismiss: context.words.commonClose,
      origin: high && belowCenter
          ? AlignmentDirectional.bottomEnd
          : AlignmentDirectional.topEnd,
      heading: widget.title,
      items: [
        for (final entry in widget.options.entries)
          GlassMenuItem(
            entry.key,
            entry.value,
            null,
            checked: entry.key == widget.value,
          ),
      ],
    );
    if (mounted && selected != null) widget.select(selected);
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final row = Tooltip(
      message: widget.title,
      excludeFromSemantics: true,
      child: Semantics(
        expanded: widget.typeface ? expanded : null,
        child: PhoneRow(
          widget.title,
          leading:
              widget.typeface &&
                  MediaQuery.textScalerOf(context).scale(20) <= 24
              ? ExcludeSemantics(
                  child: text(context.words.clientAa, 18, bold: true),
                )
              : null,
          value:
              widget.detail ??
              widget.options[widget.value] ??
              widget.options.values.first,
          onTap: choose,
          disclosure: false,
          trailing: widget.typeface
              ? AnimatedRotation(
                  turns: expanded ? .25 : 0,
                  duration: motion(context, 230),
                  child: WpGlyph(
                    Icons.chevron_right,
                    size: 18,
                    color: tone.secondary,
                  ),
                )
              : WpGlyph(
                  Icons.unfold_more_rounded,
                  size: 18,
                  color: tone.secondary,
                ),
        ),
      ),
    );
    if (!widget.typeface) return row;
    return Column(
      children: [
        row,
        readingResize(
          motion(context, 285),
          child: expanded
              ? Column(
                  children: [
                    for (final entry in widget.options.entries)
                      Semantics(
                        selected: entry.key == widget.value,
                        button: true,
                        child: InkWell(
                          onTap: () {
                            setState(() => expanded = false);
                            widget.select(entry.key);
                          },
                          child: Padding(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 20,
                              vertical: 14,
                            ),
                            child: Row(
                              spacing: 12,
                              children: [
                                Expanded(
                                  child: Text(
                                    entry.value,
                                    style:
                                        type(
                                          21,
                                          book: entry.key == 'newsreader',
                                          color: tone.ink,
                                        ).copyWith(
                                          fontFamily: entry.key == 'inter'
                                              ? 'Inter'
                                              : null,
                                        ),
                                  ),
                                ),
                                PhoneCheck(entry.key == widget.value),
                              ],
                            ),
                          ),
                        ),
                      ),
                  ],
                )
              : const SizedBox(width: double.infinity),
        ),
      ],
    );
  }
}
