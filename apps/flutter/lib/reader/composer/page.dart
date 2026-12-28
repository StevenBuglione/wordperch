import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/faded_glass.dart';
import '../../ui/paper_glow.dart';
import '../../ui/spoken_turn.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../chats/arriving.dart';
import '../chats/waiting.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import '../watch/film_capsule.dart';
import '../watch/film_run.dart';
import '../wide/beside.dart';
import '../wide/column.dart';
import 'book_tint.dart';
import 'chips.dart';
import 'desk.dart';
import 'dock.dart';
import 'header.dart';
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
    this.film,
    this.barred = false,
    this.headed = false,
    this.closes = false,
    super.key,
  });
  final ChatDesk desk;
  final bool active, history, closes, barred, headed;
  final ValueChanged<bool>? toggleHistory;
  final ValueChanged<BuildContext> models;
  final VoidCallback? back;
  final Widget? playing;
  final FilmRun? film;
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
      const header = ChatDock.header;
      final capsule = switch (film) {
        final run? when !barred || FilmCapsule.due(context) => FilmCapsule(run),
        _ => null,
      };
      final lit = BesideList.of(context) != null;
      return BookTint(
        desk.session,
        book,
        (context, colors) => Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            if (!lit)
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
                      if (tone == Tones.paper && book != null)
                        PaperGlow(colors),
                      AnimatedOpacity(
                        opacity: desk.empty && arriving == null ? .12 : .86,
                        duration: motion(context, 600),
                        child: ColoredBox(color: tone.navigationCanvas),
                      ),
                    ],
                  ),
                ),
              ),
            SpokenTurn(
              1,
              child: GestureDetector(
                behavior: HitTestBehavior.translucent,
                excludeFromSemantics: true,
                onTap: desk.focus.unfocus,
                child: ListenableBuilder(
                  listenable: desk.reach,
                  builder: (context, _) {
                    final below = displayOf(context).roomy
                        ? PhoneChrome.clearanceOf(context)
                        : safeBottom;
                    final bottom =
                        desk.height.value + desk.above.value + 12 + below;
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
            ),
            Positioned(
              top: 6,
              left: WideColumn.side(context),
              right: WideColumn.side(context),
              child: SpokenTurn(
                0,
                child: ValueListenableBuilder(
                  valueListenable: desk.roomy,
                  builder: (context, roomy, head) {
                    final covered = roomy && !headed && capsule == null;
                    return IgnorePointer(
                      ignoring: covered,
                      child: ExcludeSemantics(
                        excluding: covered,
                        child: FadedGlass.towards(
                          covered ? 0 : 1,
                          duration: motion(context, 180),
                          child: head!,
                        ),
                      ),
                    );
                  },
                  child: ChatHeader(
                    desk,
                    models: models,
                    back: back,
                    closes: closes,
                    playing: film == null ? playing : capsule,
                    showHistory: toggleHistory == null
                        ? null
                        : () => toggleHistory!(true),
                  ),
                ),
              ),
            ),
          ],
        ),
      );
    },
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
        final side = WideColumn.side(
          context,
          most: WideColumn.talk(MediaQuery.sizeOf(context).width),
        );
        final cover = (room * .40).clamp(120.0, 230.0);
        final beside = tight && room >= 150 && box.maxWidth >= 480;
        final rows = desk.unconnected || desk.offline || (tight && !beside)
            ? const <(String, IconData, VoidCallback)>[]
            : starters(context);
        return Padding(
          padding: EdgeInsets.fromLTRB(side, top, side, bottom),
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
