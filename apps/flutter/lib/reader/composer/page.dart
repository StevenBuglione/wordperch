import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/paper_glow.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../chat/chats.dart';
import '../chat/phone_history.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import 'book_tint.dart';
import 'desk.dart';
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
    super.key,
  });
  final ChatDesk desk;
  final bool active, history;
  final ValueChanged<bool>? toggleHistory;
  final VoidCallback models;
  final VoidCallback? back;
  final Widget? playing;
  final double safeBottom;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: desk,
    builder: (context, _) {
      final chat = desk.chat;
      final book = desk.bookTitle == null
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
              left: 0,
              right: 0,
              bottom: -edge.bottom,
              child: IgnorePointer(
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    BookLight(
                      desk.session,
                      desk.book,
                      const SizedBox.expand(),
                      navigation: true,
                      dim: .18,
                    ),
                    if (tone == Tones.paper && desk.book != null)
                      PaperGlow(colors),
                    AnimatedOpacity(
                      opacity: desk.empty ? .12 : .86,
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
                  if (chat.thread == null && chat.busy && desk.empty) {
                    return const Center(
                      child: CircularProgressIndicator.adaptive(),
                    );
                  }
                  return desk.empty
                      ? _Empty(desk, top: header, bottom: bottom)
                      : Turns(
                          desk,
                          colors: colors,
                          top: header,
                          bottom: bottom,
                        );
                },
              ),
            ),
            if (!desk.empty)
              Positioned(
                top: -edge.top,
                left: 0,
                right: 0,
                height: edge.top + header + 22,
                child: _HeaderFade(tone.navigationCanvas),
              ),
            Positioned(
              top: 6,
              left: 20,
              right: 20,
              child: _Header(
                desk,
                models: models,
                back: back,
                playing: playing,
                showHistory: toggleHistory == null
                    ? null
                    : () {
                        desk.focus.unfocus();
                        toggleHistory!(true);
                      },
              ),
            ),
            if (active && toggleHistory != null)
              PhoneHistory(
                open: history,
                close: () => toggleHistory!(false),
                width: (MediaQuery.sizeOf(context).width - 44).clamp(
                  248.0,
                  450.0,
                ),
                child: FocusScope(
                  child: Material(
                    color: tone.raised,
                    borderRadius: const BorderRadius.horizontal(
                      right: Radius.circular(28),
                    ),
                    clipBehavior: Clip.antiAlias,
                    child: Padding(
                      padding: MediaQuery.paddingOf(
                        Navigator.of(context).context,
                      ),
                      child: Chats(
                        chat.remote,
                        feed: desk.session.activity,
                        active: active && history,
                        close: () => toggleHistory!(false),
                        open: (id) async {
                          toggleHistory!(false);
                          if (id == null) {
                            desk.fresh();
                          } else {
                            await desk.open(id);
                          }
                        },
                      ),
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

class _HeaderFade extends StatelessWidget {
  const _HeaderFade(this.page);
  final Color page;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            for (final cover in const [1.0, 1.0, .74, .3, .08, 0.0])
              page.withValues(alpha: cover),
          ],
          stops: const [0, .78, .85, .91, .96, 1],
        ),
      ),
    ),
  );
}

class _Header extends StatelessWidget {
  const _Header(
    this.desk, {
    required this.models,
    this.showHistory,
    this.back,
    this.playing,
  });
  final Widget? playing;
  final ChatDesk desk;
  final VoidCallback models;
  final VoidCallback? showHistory, back;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final title = desk.chat.thread?['title'] as String?;
    final model = desk.chat.selected;
    final account = PhoneChrome.accountOf(context);
    final name = model?.label ?? context.words.composerPickModel;
    final talking = title != null && !desk.empty;
    return SizedBox(
      height: 48,
      child: Row(
        children: [
          if (back case final leave?)
            GlassSurface(
              child: circle(
                context.words.composerBack,
                Icons.arrow_back_ios_new,
                leave,
                flat: true,
                size: 46,
              ),
            )
          else if (showHistory case final open?)
            GlassSurface(
              child: circle(
                context.words.composerHistory,
                Icons.short_text_rounded,
                open,
                flat: true,
                size: 46,
              ),
            ),
          Expanded(
            child: desk.unconnected
                ? const SizedBox.shrink()
                : Center(
                    child: Press(
                      '${context.words.composerPickModel}, $name',
                      models,
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 12),
                        child: BarTitle(
                          Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            children: [
                              if (talking)
                                text(
                                  title,
                                  16,
                                  weight: FontWeight.w600,
                                  tracking: -.25,
                                  height: 1.2,
                                  lines: 1,
                                ),
                              Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  Flexible(
                                    child: text(
                                      name,
                                      talking ? 13.5 : 17,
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
                      radius: 18,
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
    final book = desk.book;
    final tone = Tones.of(context);
    return LayoutBuilder(
      builder: (context, box) {
        final room = box.maxHeight - top - bottom;
        final tight = room < 330;
        final large = MediaQuery.textScalerOf(context).scale(17) > 26;
        final cover = (room * .40).clamp(120.0, 230.0);
        final rows = desk.unconnected || desk.offline || tight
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
                    child: _subject(
                      context,
                      book,
                      tight || large ? (tight ? 0 : 110) : cover,
                    ),
                  ),
                ),
              ),
              for (final (label, icon, run) in rows)
                Press(
                  label,
                  run,
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      vertical: 11,
                      horizontal: 6,
                    ),
                    child: Row(
                      children: [
                        WpGlyph(icon, size: 20, color: tone.coverCaption),
                        gap(14),
                        Expanded(child: text(label, 17, tracking: -.2)),
                      ],
                    ),
                  ),
                  grow: false,
                  radius: 14,
                ),
              gap(8),
            ],
          ),
        );
      },
    );
  }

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
            BookCover(desk.session, book, cover, lifted: true),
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
            ),
          ],
        ],
      ),
      grow: false,
      radius: 24,
    );
  }
}
