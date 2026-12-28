import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../data/api.dart';
import '../../data/conversations.dart';
import '../../data/edition.dart';
import '../../data/highlights.dart';
import '../../domain/chat_attachment.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/faded_glass.dart';
import '../../ui/haptics.dart';
import '../../ui/row_ring.dart';
import '../../ui/wp_glyph.dart';
import '../chat/phone_sheet.dart';
import '../chat/pick_book.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../helpers/list_page.dart';
import '../i18n/language.dart';
import 'chips.dart';
import 'desk.dart';
import 'extras.dart';
import 'model_picker.dart' show modelPurpose;

class ComposerPanels extends StatelessWidget {
  const ComposerPanels(
    this.desk,
    this.panel, {
    required this.colors,
    super.key,
  });
  final ChatDesk desk;
  final ValueNotifier<ComposerPanel> panel;
  final CoverTint colors;

  void close() => panel.value = ComposerPanel.none;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([panel, desk.draft, desk]),
    builder: (context, _) {
      final open = panel.value;
      final child = switch (open) {
        ComposerPanel.none => null,
        ComposerPanel.add => _AddMenu(desk, close),
        ComposerPanel.actions => _actions(context),
        ComposerPanel.models => _models(context),
      };
      return AnimatedSwitcher(
        duration: motion(context, 260),
        reverseDuration: motion(context, 150),
        layoutBuilder: (current, previous) => Stack(
          alignment: AlignmentDirectional.bottomStart,
          children: [...previous, ?current],
        ),
        transitionBuilder: (child, progress) => AnimatedBuilder(
          animation: progress,
          child: child,
          builder: (context, child) {
            final t = const Cubic(.3, 1.3, .4, 1).transform(progress.value);
            return Transform.scale(
              scale: .55 + .45 * t,
              alignment: const Alignment(-.86, 1.1),
              child: FadedGlass(progress.value * 2.2, child: child!),
            );
          },
        ),
        child: child == null
            ? const SizedBox.shrink()
            : ConstrainedBox(
                key: ValueKey(open),
                constraints: BoxConstraints(
                  maxWidth: open == ComposerPanel.models ? 330 : 304,
                  maxHeight: MediaQuery.sizeOf(context).height * .46,
                ),
                child: child,
              ),
      );
    },
  );

  Widget? _actions(BuildContext context) {
    final found = ChatAction.matching(desk.draft.text).toList();
    if (found.isEmpty) return null;
    return PanelGlass(
      ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.symmetric(vertical: 8),
        children: [
          for (final action in found)
            PanelLine(
              title: action.title(context.words),
              note: action.note(context.words),
              leading: WpGlyph(
                action.icon,
                size: 21,
                color: Tones.of(context).ink,
              ),
              run: () {
                Haptics.press();
                close();
                desk.draft.clear();
                unawaited(desk.send(action: action));
              },
            ),
        ],
      ),
    );
  }

  Widget? _models(BuildContext context) {
    final text = desk.draft.text;
    final at = text.lastIndexOf('@');
    if (at < 0) return null;
    final term = text.substring(at + 1).toLowerCase();
    final all = desk.chat.models?.accounts.expand((a) => a.models) ?? const [];
    final recent = desk.chat.models?.recent ?? const [];
    final found = [
      ...recent
          .map((id) => all.where((m) => m.id == id).firstOrNull)
          .whereType<Model>(),
      ...all.where((m) => !recent.contains(m.id)),
    ].where((m) => m.enabled && m.matches([term])).take(4).toList();
    if (found.isEmpty) return null;
    return PanelGlass(
      ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.symmetric(vertical: 8),
        children: [
          for (final model in found)
            PanelLine(
              title: model.label,
              note: modelPurpose(context.words, model),
              leading: DefaultTextStyle(
                style: TextStyle(color: Tones.of(context).ink),
                child:
                    ProviderMark.of(
                      model.owner.provider,
                    )?.glyph(20, tinted: true) ??
                    const SizedBox(width: 20),
              ),
              checked: model.id == desk.chat.selected?.id,
              run: () {
                Haptics.set();
                desk.draft.value = TextEditingValue(
                  text: text.substring(0, at),
                  selection: TextSelection.collapsed(offset: at),
                );
                close();
                unawaited(desk.chat.choose(model));
              },
            ),
        ],
      ),
    );
  }
}

extension ActionFace on ChatAction {
  String title(ReaderStrings words) => switch (this) {
    ChatAction.recap => words.composerRecap,
    ChatAction.quiz => words.composerQuiz,
    ChatAction.people => words.composerXray,
    ChatAction.explain => words.composerExplain,
  };
  String note(ReaderStrings words) => switch (this) {
    ChatAction.recap => words.composerRecapHint,
    ChatAction.quiz => words.composerQuizHint,
    ChatAction.people => words.composerXrayHint,
    ChatAction.explain => words.composerExplainHint,
  };
  IconData get icon => switch (this) {
    ChatAction.recap => Icons.history,
    ChatAction.quiz => Icons.help_outline,
    ChatAction.people => Icons.people_outline,
    ChatAction.explain => Icons.lightbulb_outline,
  };
}

class PanelGlass extends StatelessWidget {
  const PanelGlass(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => GlassSurface(
    radius: UiCorner.menu,
    child: Material(type: MaterialType.transparency, child: child),
  );
}

class PanelLine extends StatelessWidget {
  const PanelLine({
    required this.title,
    required this.run,
    this.note,
    this.leading,
    this.checked = false,
    this.enabled = true,
    super.key,
  });
  final String title;
  final String? note;
  final Widget? leading;
  final bool checked, enabled;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Semantics(
      selected: checked,
      child: RowRing(
        (focused) => InkWell(
          onFocusChange: focused,
          onTap: enabled ? run : null,
          splashColor: Colors.transparent,
          highlightColor: tone.ink.withValues(alpha: .08),
          child: Opacity(
            opacity: enabled ? 1 : .45,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 18,
                  vertical: 8,
                ),
                child: Row(
                  children: [
                    if (leading case final mark?) ...[
                      SizedBox(width: 26, child: Center(child: mark)),
                      gap(14),
                    ],
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        mainAxisAlignment: MainAxisAlignment.center,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          text(title, 17, tracking: -.2, height: 1.22),
                          if (note case final line?)
                            text(
                              line,
                              14,
                              color: muted,
                              height: 1.25,
                              lines: 2,
                              phone: PhoneText.second,
                            ),
                        ],
                      ),
                    ),
                    if (checked) ...[
                      gap(10),
                      WpGlyph(Icons.check, size: 19, color: tone.accent),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _AddMenu extends StatelessWidget {
  const _AddMenu(this.desk, this.close);
  final ChatDesk desk;
  final VoidCallback close;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final book = desk.chat.book?.id ?? desk.chat.thread?['book'] as String?;
    final title = desk.chat.contextTitle;
    final model = desk.chat.selected;
    final files = ChatExtras.of(context)?.pick;
    final navigator = Navigator.of(context).context;
    final bar = CollectionChrome.of(context);
    Widget icon(IconData mark) => WpGlyph(mark, size: 21, color: tone.ink);
    void then(Future<void> Function() open) {
      Haptics.press();
      close();
      desk.focus.unfocus();
      unawaited(open());
    }

    return PanelGlass(
      ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.symmetric(vertical: 8),
        children: [
          if (book != null && title != null) ...[
            PanelLine(
              title: context.words.composerPassage,
              note: context.words.composerPassageHint,
              leading: QuoteMark(20, tone.ink),
              run: () => then(() => pickPassage(navigator, desk, book)),
            ),
            PanelLine(
              title: context.words.composerHighlights,
              leading: icon(Icons.highlight_outlined),
              run: () => then(() => pickHighlight(navigator, desk, book)),
            ),
          ],
          PanelLine(
            title: title == null
                ? context.words.composerChooseBook
                : context.words.composerAnotherBook,
            leading: icon(Icons.auto_stories_outlined),
            run: () => then(() => pickBook(navigator, desk)),
          ),
          if (desk.session.reader.helpers && !desk.offline)
            PanelLine(
              title: context.words.helpersTitle,
              leading: icon(Icons.lightbulb_outline),
              run: () =>
                  then(() => openHelpers(navigator, desk.session, bar: bar)),
            ),
          if (files != null) ...[
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 6, horizontal: 18),
              child: SizedBox(
                height: .6,
                child: ColoredBox(color: tone.ink.withValues(alpha: .16)),
              ),
            ),
            for (final photo in [true, false])
              PanelLine(
                title: photo
                    ? context.words.composerPhoto
                    : context.words.composerFile,
                note: photo && model != null && !model.vision
                    ? context.words.composerCantSee(model.label)
                    : null,
                enabled: model?.vision ?? false,
                leading: icon(
                  photo ? Icons.image_outlined : Icons.folder_outlined,
                ),
                run: () => then(() async {
                  final item = await files(photo: photo);
                  if (item != null) desk.attach(item);
                }),
              ),
          ],
        ],
      ),
    );
  }
}

Future<void> pickBook(BuildContext context, ChatDesk desk) async {
  final choice = await chooseChatBook(context, desk.session, desk.chat);
  if (choice == null) return;
  desk.useBook(choice.book);
  if (choice.prompt case final line?) desk.write(line);
}

Future<void> pickHighlight(
  BuildContext context,
  ChatDesk desk,
  String book,
) async {
  final rows = Highlights(
    desk.session.api,
  ).page(HighlightFilter(book: book)).then((page) => page.rows);
  final picked = await showChatSheet<Json>(
    context,
    (w) => w.composerHighlights,
    (scroll) => Pending(
      rows,
      (items) => items.isEmpty
          ? Notice(context.words.composerNothingMarked)
          : ListView.separated(
              controller: scroll,
              padding: EdgeInsets.fromLTRB(
                UiEdge.page,
                12,
                UiEdge.page,
                24 + MediaQuery.paddingOf(context).bottom,
              ),
              itemCount: items.length,
              separatorBuilder: (context, _) => _rule(context),
              itemBuilder: (context, i) => _QuoteRow(
                items[i]['quote'] as String? ?? '',
                note: notePiece(items[i]['note'] as String? ?? ''),
                run: () => Navigator.pop(context, items[i]),
              ),
            ),
    ),
  );
  if (picked == null) return;
  final quote = picked['quote'] as String? ?? '';
  desk.attach(
    ChatAttachment(
      kind: AttachmentKind.highlight,
      title: ChatAttachment.excerpt(quote),
      body: ChatAttachment.clip(quote, ChatAttachment.quoteLimit),
      book: book,
      chapter: picked['chapter'] as int?,
    ),
  );
}

Widget _rule(BuildContext context) => SizedBox(
  height: .6,
  child: ColoredBox(color: Tones.of(context).ink.withValues(alpha: .13)),
);

class _QuoteRow extends StatelessWidget {
  const _QuoteRow(
    this.quote, {
    required this.run,
    this.note,
    this.here = false,
  });
  final String quote;
  final String? note;
  final bool here;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Press(
    quote,
    run,
    Padding(
      padding: const EdgeInsets.symmetric(vertical: 15),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 6,
        children: [
          if (here)
            text(
              context.words.composerHereNow,
              14,
              weight: FontWeight.w500,
              color: Tones.of(context).accent,
              phone: PhoneText.second,
            ),
          text(
            quote,
            19,
            book: true,
            height: 1.38,
            lines: 5,
            phone: PhoneText.body,
          ),
          if (note case final line? when line.isNotEmpty)
            text(line, 15, color: muted, lines: 2),
        ],
      ),
    ),
    grow: false,
    radius: 12,
  );
}

typedef _Page = ({List<String> lines, int here, int? chapter});

Future<_Page> _pageOf(ChatDesk desk, String book) async {
  final spot = desk.session.readingSpot.value;
  final ready = spot?.ready;
  final String source;
  var offset = 0;
  if (ready != null && ready.bookId == book) {
    source = ready.source;
    offset = ready.offset;
  } else {
    final editions = Editions(desk.session.api);
    final edition = await editions.prepare(book, opening: false);
    final at = ((desk.chat.book?.chapter ?? desk.chapter ?? 1) - 1).clamp(
      0,
      edition.chapters.length - 1,
    );
    source = await editions.chapter(edition, edition.chapters[at]);
  }
  final lines = <String>[];
  var here = 0;
  for (final found in RegExp(r'[^\n]+').allMatches(source)) {
    final line = found.group(0)!.trim();
    if (line.length < 24) continue;
    if (found.start <= offset) here = lines.length;
    lines.add(line);
  }
  return (lines: lines, here: here, chapter: spot?.chapterSaid ?? desk.chapter);
}

Future<void> pickPassage(
  BuildContext context,
  ChatDesk desk,
  String book,
) async {
  final page = _pageOf(desk, book);
  final picked = await showChatSheet<(String, int?)>(
    context,
    (w) => w.composerPassage,
    (scroll) => Pending(
      page,
      (page) => ListView.separated(
        controller: scroll,
        padding: EdgeInsets.fromLTRB(
          UiEdge.page,
          8,
          UiEdge.page,
          24 + MediaQuery.paddingOf(context).bottom,
        ),
        itemCount: page.lines.length - page.here,
        separatorBuilder: (context, _) => _rule(context),
        itemBuilder: (context, i) => _QuoteRow(
          page.lines[page.here + i],
          here: i == 0 && page.here > 0,
          run: () =>
              Navigator.pop(context, (page.lines[page.here + i], page.chapter)),
        ),
      ),
    ),
  );
  if (picked == null) return;
  desk.attach(ChatAttachment.quote(picked.$1, book: book, chapter: picked.$2));
}
