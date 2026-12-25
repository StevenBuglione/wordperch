import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/pane_stack.dart';
import '../../ui/paper_glow.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../chats/arriving.dart';
import '../chats/line.dart';
import '../chats/waiting.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import 'book_tint.dart';
import 'chips.dart';
import 'desk.dart';
import 'notice_room.dart';
import 'panels.dart';
import 'turns.dart';

class ChatPage extends StatelessWidget {
  const ChatPage(
    this.desk, {
    required this.active,
    required this.history,
    required this.toggleHistory,
    required this.models,
    required this.safeBottom,
    this.back,
    this.playing,
    this.closes = false,
    super.key,
  });
  final ChatDesk desk;
  final bool active, history, closes;
  final ValueChanged<bool>? toggleHistory;
  final ValueChanged<BuildContext> models;
  final VoidCallback? back;
  final Widget? playing;
  final double safeBottom;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: desk,
    builder: (context, _) {
      final chat = desk.chat;
      final arriving = ChatArrival.of(context)?.chat;
      final book = arriving != null
          ? arriving.books.firstOrNull?.id
          : desk.bookTitle == null
          ? null
          : chat.thread?['book'] as String? ?? chat.book?.id;
      final edge = PhoneChrome.backgroundOf(context);
      final tone = Tones.of(context);
      const header = 64.0;
      return BookTint(
        desk.session,
        book,
        (context, colors) => Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            Positioned(
              top: -edge.top,
              left: -edge.left,
              right: -edge.right,
              bottom: -edge.bottom,
              child: IgnorePointer(
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    BookLight(
                      desk.session,
                      arriving == null ? desk.book : null,
                      const SizedBox.expand(),
                      navigation: true,
                      dim: .18,
                    ),
                    if (tone == Tones.paper && book != null) PaperGlow(colors),
                    AnimatedOpacity(
                      opacity: desk.empty && arriving == null ? .12 : .86,
                      duration: motion(context, 600),
                      child: ColoredBox(color: tone.navigationCanvas),
                    ),
                  ],
                ),
              ),
            ),
            GestureDetector(
              behavior: HitTestBehavior.translucent,
              onTap: desk.focus.unfocus,
              child: ValueListenableBuilder(
                valueListenable: desk.height,
                builder: (context, height, _) {
                  final bottom = height + 12 + safeBottom;
                  if (arriving != null) {
                    return const WaitingWords(top: header);
                  }
                  if (chat.thread == null && chat.busy && desk.empty) {
                    return const WaitingWords(top: header);
                  }
                  return desk.empty
                      ? _Empty(desk, top: header, bottom: bottom)
                      : NoticeRoom(
                          desk,
                          taken: bottom,
                          builder: (_, lift) => Turns(
                            desk,
                            key: ValueKey(desk.moved.value),
                            colors: colors,
                            top: header,
                            bottom: bottom,
                            lift: lift,
                          ),
                        );
                },
              ),
            ),
            Positioned(
              top: 6,
              left: 20,
              right: 20,
              child: ValueListenableBuilder(
                valueListenable: desk.roomy,
                builder: (context, covered, head) => IgnorePointer(
                  ignoring: covered,
                  child: ExcludeSemantics(
                    excluding: covered,
                    child: FadedGlass.towards(
                      covered ? 0 : 1,
                      duration: motion(context, 180),
                      child: head!,
                    ),
                  ),
                ),
                child: _Header(
                  desk,
                  models: models,
                  back: back,
                  closes: closes,
                  playing: playing,
                  showHistory: toggleHistory == null
                      ? null
                      : () => toggleHistory!(true),
                ),
              ),
            ),
          ],
        ),
      );
    },
  );
}

class _Header extends StatelessWidget {
  const _Header(
    this.desk, {
    required this.models,
    this.showHistory,
    this.back,
    this.playing,
    this.closes = false,
  });
  final bool closes;
  final Widget? playing;
  final ChatDesk desk;
  final ValueChanged<BuildContext> models;
  final VoidCallback? showHistory, back;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final arriving = ChatArrival.of(context)?.chat;
    final title = arriving?.title ?? desk.chat.thread?['title'] as String?;
    final model = desk.chat.selected;
    final account = PhoneChrome.accountOf(context);
    final name = model?.label ?? context.words.composerPickModel;
    final talking = title != null && (arriving != null || !desk.empty);
    return SizedBox(
      height: 48,
      child: Row(
        children: [
          if (back case final leave?)
            GlassSurface(
              child: circle(
                closes ? context.words.commonClose : context.words.composerBack,
                closes ? Icons.close : Icons.arrow_back_ios_new,
                leave,
                flat: true,
                size: 46,
              ),
            )
          else if (showHistory case final open?)
            SharedPiece(
              'chats',
              lands: true,
              child: GlassSurface(
                child: circle(
                  context.words.composerHistory,
                  Icons.short_text_rounded,
                  open,
                  flat: true,
                  size: 46,
                ),
              ),
            ),
          Expanded(
            child: desk.unconnected
                ? const SizedBox.shrink()
                : Center(
                    child: _Capsule(
                      desk.empty && arriving == null,
                      Builder(
                        builder: (button) => Press(
                          '${context.words.composerPickModel}, $name',
                          () => models(button),
                          Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 16),
                            child: BarTitle(
                              most: talking ? 1.2 : 1.35,
                              Column(
                                mainAxisAlignment: MainAxisAlignment.center,
                                children: [
                                  if (talking)
                                    ChatTitle(
                                      arriving?.id ??
                                          desk.chat.thread!['id'] as String,
                                      title,
                                      lands: true,
                                    ),
                                  Row(
                                    mainAxisSize: MainAxisSize.min,
                                    children: [
                                      Flexible(
                                        child: text(
                                          name,
                                          talking ? 13.5 : 17,
                                          phone: talking
                                              ? PhoneText.note
                                              : null,
                                          weight: talking
                                              ? FontWeight.w500
                                              : FontWeight.w600,
                                          tracking: talking ? -.05 : -.3,
                                          color: talking ? muted : white,
                                          height: 1.2,
                                          lines: 1,
                                        ),
                                      ),
                                      gap(4),
                                      WpGlyph(
                                        Icons.expand_more,
                                        size: talking ? 12 : 15,
                                        color: tone.secondary,
                                      ),
                                    ],
                                  ),
                                ],
                              ),
                            ),
                          ),
                          grow: false,
                          radius: UiCorner.group,
                        ),
                      ),
                    ),
                  ),
          ),
          if (playing case final now?) ...[now, if (!desk.empty) gap(8)],
          if (desk.empty && playing != null)
            const SizedBox.shrink()
          else if (desk.empty && account != null)
            account
          else
            GlassSurface(
              child: circle(
                context.words.composerFresh,
                Icons.edit_square,
                desk.fresh,
                flat: true,
                size: 46,
              ),
            ),
        ],
      ),
    );
  }
}

class _Capsule extends StatelessWidget {
  const _Capsule(this.bare, this.child);
  final bool bare;
  final Widget child;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 8),
    child: bare
        ? BesideGlass(child)
        : GlassSurface(child: SizedBox(height: 46, child: child)),
  );
}

class _Empty extends StatelessWidget {
  const _Empty(this.desk, {required this.top, required this.bottom});
  final ChatDesk desk;
  final double top, bottom;

  List<(String, IconData, VoidCallback)> starters(BuildContext context) {
    final book = desk.book;
    void ask(String words) => unawaited(desk.send(words: words));
    void act(ChatAction action) => unawaited(desk.send(action: action));
    if (book == null) {
      return [
        (
          context.words.composerNextRead,
          Icons.auto_stories_outlined,
          () => ask(context.words.composerNextRead),
        ),
      ];
    }
    if (book.percent == 0) {
      return [
        (
          context.words.composerWhatAbout,
          Icons.menu_book_outlined,
          () => ask(context.words.composerWhatAbout),
        ),
        (
          context.words.composerIsItForMe,
          Icons.lightbulb_outline,
          () => ask(context.words.composerIsItForMe),
        ),
      ];
    }
    final chapter = desk.chapter;
    return [
      (
        context.words.composerCatchUp,
        Icons.history,
        () => act(ChatAction.recap),
      ),
      (
        context.words.composerPeople,
        Icons.people_outline,
        () => act(ChatAction.people),
      ),
      (
        chapter == null
            ? context.words.composerQuiz
            : context.words.composerQuizChapter(chapter),
        Icons.help_outline,
        () => act(ChatAction.quiz),
      ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final book = desk.subject;
    return LayoutBuilder(
      builder: (context, box) {
        final room = box.maxHeight - top - bottom;
        if (room < 48) return const SizedBox.shrink();
        final tight = room < 330;
        final large = MediaQuery.textScalerOf(context).scale(17) > 26;
        final cover = (room * .40).clamp(120.0, 230.0);
        final beside = tight && room >= 150 && box.maxWidth >= 480;
        final rows = desk.unconnected || desk.offline || (tight && !beside)
            ? const <(String, IconData, VoidCallback)>[]
            : starters(context);
        return Padding(
          padding: EdgeInsets.fromLTRB(20, top, 20, bottom),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Expanded(
                child: Center(
                  child: SingleChildScrollView(
                    child: Column(
                      children: [
                        _subject(
                          context,
                          book,
                          tight || large ? (tight ? 0 : 110) : cover,
                        ),
                        if (desk.unconnected && !desk.offline)
                          _needsAccount(context),
                      ],
                    ),
                  ),
                ),
              ),
              if (beside)
                Center(
                  child: SideFade(
                    SingleChildScrollView(
                      scrollDirection: Axis.horizontal,
                      child: Row(
                        spacing: 10,
                        children: [
                          for (final row in rows)
                            _starter(context, row, stretch: false),
                        ],
                      ),
                    ),
                  ),
                )
              else
                for (final row in rows) _starter(context, row, stretch: true),
              gap(8),
            ],
          ),
        );
      },
    );
  }

  Widget _starter(
    BuildContext context,
    (String, IconData, VoidCallback) starter, {
    required bool stretch,
  }) {
    final (label, icon, run) = starter;
    final words = text(label, 17, tracking: -.2);
    return Press(
      label,
      run,
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 11, horizontal: 6),
        child: Row(
          mainAxisSize: stretch ? MainAxisSize.max : MainAxisSize.min,
          children: [
            WpGlyph(icon, size: 20, color: Tones.of(context).coverCaption),
            gap(stretch ? 14 : 10),
            if (stretch) Expanded(child: words) else words,
          ],
        ),
      ),
      grow: false,
      radius: UiCorner.cell,
    );
  }

  Widget _needsAccount(BuildContext context) => Container(
    constraints: const BoxConstraints(maxWidth: 300),
    padding: const EdgeInsets.only(top: 26, bottom: 8),
    child: Column(
      spacing: 6,
      children: [
        text(
          context.words.composerNeedsAccount,
          17,
          weight: FontWeight.w600,
          tracking: -.2,
          height: 1.35,
          align: TextAlign.center,
        ),
        text(
          context.words.composerWithoutAccount,
          16,
          color: muted,
          height: 1.35,
          align: TextAlign.center,
          phone: PhoneText.second,
        ),
      ],
    ),
  );

  Widget _subject(BuildContext context, CatalogBook? book, double cover) {
    final host = Navigator.of(context).context;
    void choose() => unawaited(pickBook(host, desk));
    if (book == null) {
      return Column(
        spacing: 18,
        children: [
          text(
            context.words.composerAnyBook,
            25,
            weight: FontWeight.w700,
            tracking: -.6,
            height: 1.18,
            align: TextAlign.center,
            phone: PhoneText.heading,
          ),
          Press(
            context.words.composerChooseBook,
            choose,
            Padding(
              padding: const EdgeInsets.all(10),
              child: text(
                context.words.composerChooseBook,
                17,
                weight: FontWeight.w500,
                color: Tones.of(context).accent,
              ),
            ),
          ),
        ],
      );
    }
    return Press(
      '${book.title}, ${context.words.composerAnotherBook}',
      choose,
      Column(
        children: [
          if (cover > 0) ...[
            BookCover(
              desk.session,
              book,
              cover,
              lifted: true,
              cut: CoverCut.whole,
            ),
            gap(20),
          ],
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Flexible(
                child: text(
                  book.title,
                  25,
                  weight: FontWeight.w700,
                  tracking: -.6,
                  height: 1.16,
                  lines: 2,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                ),
              ),
              gap(6),
              WpGlyph(
                Icons.expand_more,
                size: 17,
                color: Tones.of(context).coverCaption,
              ),
            ],
          ),
          if (book.percent > 0 && desk.chapter != null) ...[
            gap(5),
            text(
              context.words.composerChapterName(desk.chapter!),
              16,
              color: Tones.of(context).coverCaption,
              phone: PhoneText.body,
            ),
          ],
        ],
      ),
      grow: false,
      radius: 24,
    );
  }
}
