import 'package:material_ui/material_ui.dart';

import '../../domain/text_anchor.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../passage_lift.dart';
import 'passage_deck.dart';

enum PassageChoice { note, talk }

Future<PassageChoice?> showPhonePassage(
  BuildContext context, {
  required String label,
  required String quote,
  bool selected = false,
  PassageDeckState<PassageChoice>? deck,
  bool canAnnotate = false,
  ValueChanged<double>? onNoteHeight,
  Future<VoidCallback?>? talk,
}) {
  FocusManager.instance.primaryFocus?.unfocus();
  final tone = Tones.of(context);
  final host =
      deck ??
      context.findAncestorStateOfType<PassageDeckState<PassageChoice>>();
  final embedded = host != null;
  Widget content(BuildContext c, void Function(PassageChoice?) finish) {
    final w = c.words;
    final title = selected ? w.aiSelectedPassage : w.tvReaderCited;
    return SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 36,
            height: 5,
            margin: const EdgeInsets.only(top: 7, bottom: 4),
            decoration: pane(fill: tone.ink.withValues(alpha: .28)),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14),
            child: Row(
              children: [
                if (embedded)
                  circle(
                    w.appBack,
                    Icons.arrow_back_ios_new,
                    () => finish(null),
                  )
                else
                  circle(w.commonClose, Icons.close, () => finish(null)),
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      title,
                      18,
                      bold: true,
                      tracking: -.3,
                      lines: 2,
                      align: TextAlign.center,
                    ),
                  ),
                ),
                const SizedBox(width: 44),
              ],
            ),
          ),
          Flexible(
            fit: embedded ? FlexFit.tight : FlexFit.loose,
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(24, 24, 24, 26),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  text(quote, 23, book: true, height: 1.36),
                  gap(20),
                  Row(
                    children: [
                      WpGlyph(
                        Icons.menu_book_outlined,
                        size: 18,
                        color: tone.secondary,
                      ),
                      gap(9),
                      Expanded(child: text(label, 15, color: tone.secondary)),
                    ],
                  ),
                ],
              ),
            ),
          ),
          if (canAnnotate)
            Padding(
              padding: const EdgeInsets.fromLTRB(22, 0, 22, 20),
              child: FutureBuilder<VoidCallback?>(
                future: talk,
                builder: (context, available) {
                  final note = action(w.clientAddNote, Icons.edit_square, () {
                    final sheet = c.findRenderObject();
                    if (sheet is RenderBox && sheet.hasSize) {
                      onNoteHeight?.call(
                        embedded
                            ? MediaQuery.sizeOf(c).height -
                                  sheet.localToGlobal(Offset.zero).dy
                            : sheet.size.height,
                      );
                    }
                    finish(PassageChoice.note);
                  }, primary: true);
                  if (!available.hasData) {
                    return SizedBox(width: double.infinity, child: note);
                  }
                  final speak = action(
                    w.readerTalkPassage,
                    Icons.graphic_eq,
                    () => finish(PassageChoice.talk),
                    caption: w.readerTalk,
                  );
                  if (MediaQuery.textScalerOf(context).scale(17) > 21) {
                    return Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 10,
                      children: [note, speak],
                    );
                  }
                  return Row(
                    spacing: 12,
                    children: [
                      Expanded(child: note),
                      Expanded(child: speak),
                    ],
                  );
                },
              ),
            ),
        ],
      ),
    );
  }

  if (host != null) return host.present(content);
  return showReaderSheet<PassageChoice>(
    context: context,
    constraints: readingSheetConstraints(context),
    barrierColor: const Color(0x62000000),
    backgroundColor: tone.raised,
    rounded: true,
    builder: (c) => content(c, (choice) => Navigator.pop(c, choice)),
  );
}

class PhoneAskHeader extends StatelessWidget {
  const PhoneAskHeader({
    required this.draggable,
    required this.title,
    required this.close,
    required this.expand,
    required this.minimize,
    required this.restore,
    required this.source,
    this.annotate,
    super.key,
  });

  final String title;
  final bool draggable;
  final VoidCallback close, minimize, restore;
  final VoidCallback? expand, source, annotate;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final full = expand == null;
    final target = displayOf(context).panelLayout ? 48.0 : 44.0;
    Widget tool(String name, IconData icon, VoidCallback tap) => IconButton(
      tooltip: name,
      onPressed: tap,
      style: IconButton.styleFrom(
        minimumSize: Size.square(target),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      ),
      icon: WpGlyph(icon, size: 19, color: tone.ink),
    );
    final large = MediaQuery.textScalerOf(context).scale(17) > 22;
    final head = source == null
        ? Semantics(
            header: true,
            child: text(
              title,
              17,
              bold: true,
              lines: 1,
              align: TextAlign.center,
            ),
          )
        : Press(
            w.aiSelectedPassage,
            source!,
            ConstrainedBox(
              constraints: BoxConstraints(minHeight: target),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Flexible(
                    child: text(
                      w.aiSelectedPassage,
                      16,
                      tracking: -.28,
                      weight: FontWeight.w600,
                      lines: large ? 3 : 2,
                      align: TextAlign.center,
                    ),
                  ),
                  gap(4),
                  WpGlyph(Icons.expand_more, size: 16, color: tone.secondary),
                ],
              ),
            ),
            grow: false,
          );
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!full && draggable)
          Container(
            width: 36,
            height: 5,
            margin: const EdgeInsets.only(top: 2, bottom: 5),
            decoration: pane(fill: tone.ink.withValues(alpha: .28)),
          ),
        Row(
          children: [
            GlassSurface(
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  full
                      ? tool(
                          w.adminBackToReading,
                          Icons.arrow_back_ios_new,
                          close,
                        )
                      : tool(w.commonClose, Icons.close, close),
                  if (!full && !large && annotate != null)
                    tool(w.notesNewNote, Icons.edit_square, annotate!),
                ],
              ),
            ),
            if (!full && !large && annotate == null && source == null)
              const SizedBox(width: 44),
            Expanded(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 6),
                child: head,
              ),
            ),
            GlassSurface(
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (!full) tool(w.studyMinimize, Icons.remove, minimize),
                  full
                      ? tool(w.readerSmaller, Icons.fullscreen_exit, restore)
                      : tool(w.aiOpenFullScreen, Icons.fullscreen, expand!),
                ],
              ),
            ),
          ],
        ),
      ],
    );
  }
}

class PhoneAttribution extends StatelessWidget {
  const PhoneAttribution(this.label, this.quote, {super.key});
  final String label;
  final String? quote;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final linked = quote != null && quote!.trim().isNotEmpty;
    final calm = displayOf(context).mobile;
    final color = linked && !calm
        ? GlassSurface.selection(context)
        : tone.secondary;
    final line = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        WpGlyph(Icons.menu_book_outlined, size: calm ? 18 : 17, color: color),
        gap(7),
        Flexible(
          child: text(
            label,
            calm ? 16 : 14,
            lines: 2,
            weight: calm ? null : FontWeight.w500,
            color: calm && linked ? tone.ink : color,
          ),
        ),
        if (linked) ...[
          gap(2),
          WpGlyph(Icons.chevron_right, size: 15, color: color),
        ],
      ],
    );
    if (!linked) return line;
    return Press(
      '${context.words.tvReaderCited}, $label',
      () async {
        await showPhonePassage(context, label: label, quote: quote!);
      },
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: line,
      ),
      grow: false,
    );
  }
}

class PhoneQuestionSlot extends InheritedWidget {
  const PhoneQuestionSlot(
    this.bar, {
    this.passage,
    this.window,
    required super.child,
    super.key,
  });
  final ({String href, ReadRange range, String quote})? passage;
  final PassageWindow? window;

  static PassageWindow? windowOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneQuestionSlot>()?.window;

  static ReadRange? passageOf(BuildContext context, String href, String body) {
    final mark = context
        .dependOnInheritedWidgetOfExactType<PhoneQuestionSlot>()
        ?.passage;
    if (mark == null || mark.href != href) return null;
    final range = mark.range;
    return anchorQuote(body, range.start, range.end) == mark.quote
        ? range
        : null;
  }

  final PhoneQuestionBar? bar;

  static PhoneQuestionBar? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneQuestionSlot>()?.bar;

  @override
  bool updateShouldNotify(PhoneQuestionSlot oldWidget) =>
      oldWidget.bar != bar ||
      oldWidget.passage != passage ||
      oldWidget.window != window;
}

class PhoneQuestionBar extends StatelessWidget {
  const PhoneQuestionBar(this.about, this.restore, this.close, {super.key});
  final String about;
  final VoidCallback restore, close;

  @override
  Widget build(BuildContext context) {
    return Center(
      heightFactor: 1,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 172),
        child: LayoutBuilder(
          builder: (context, box) {
            final color = GlassSurface.selection(context);
            final label = context.words.aiOpen;
            final showText =
                box.maxWidth >= 144 ||
                (box.maxWidth >= 128 &&
                    MediaQuery.textScalerOf(context).scale(16) <= 17);
            final showIcon =
                !showText || MediaQuery.textScalerOf(context).scale(16) <= 22;
            return GlassSurface(
              child: Material(
                type: MaterialType.transparency,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Flexible(
                      child: Semantics(
                        button: true,
                        label: about,
                        onTap: restore,
                        excludeSemantics: true,
                        child: Tooltip(
                          excludeFromSemantics: true,
                          message: about,
                          child: TextButton(
                            style: TextButton.styleFrom(
                              minimumSize: const Size(44, 44),
                              tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                              foregroundColor: color,
                              padding: EdgeInsets.symmetric(
                                horizontal: showText
                                    ? (box.maxWidth < 144 ? 7 : 12)
                                    : 0,
                              ),
                            ),
                            onPressed: restore,
                            child: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                if (showIcon)
                                  WpGlyph(
                                    Icons.chat_bubble_outline,
                                    size: 19,
                                    color: color,
                                  ),
                                if (showIcon && showText) gap(8),
                                if (showText)
                                  Flexible(
                                    child: Text(
                                      label,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                  ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                    circle(
                      context.words.commonClose,
                      Icons.close,
                      close,
                      flat: true,
                    ),
                  ],
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}
