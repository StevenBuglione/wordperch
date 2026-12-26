import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../kit.dart';
import '../../ui/clear_top.dart';
import '../../ui/riding_title.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../book_material.dart';
import '../book_overview.dart';
import '../components.dart';
import '../front/home_opening.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/recorded_line.dart';
import '../loan_actions.dart';
import '../phone_book_actions.dart';
import '../phone_chrome.dart';
import '../primary_bar.dart';
import 'frame.dart';
import 'opening.dart';
import 'parts.dart';
import 'room.dart';

class WideBook extends StatelessWidget {
  const WideBook(
    this.session,
    this.book,
    this.view, {
    required this.scroll,
    required this.nav,
    required this.held,
    required this.tools,
    required this.chapters,
    required this.beside,
    required this.read,
    required this.listen,
    required this.retry,
    required this.whole,
    required this.showWhole,
    this.writer,
    this.jacketKey,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final Future<Details> view;
  final ScrollController scroll;
  final PrimaryBar nav;
  final Widget? held;
  final Widget tools;
  final Widget Function(Details detail) chapters;
  final List<Widget> Function(Details detail) beside;
  final ValueChanged<CatalogBook> read, listen;
  final ValueChanged<String>? writer;
  final VoidCallback retry, showWhole;
  final bool whole;
  final Key? jacketKey;

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: Tones.of(context).navigationCanvas,
    body: WideFrame(
      nav: nav,
      session: session,
      light: BookLight(
        session,
        book,
        const SizedBox.expand(),
        dim: .08,
        navigation: true,
        detailsScroll: scroll,
      ),
      held: held,
      leading: GlassSurface(
        child: circle(
          context.words.commonBack,
          Icons.arrow_back_ios_new,
          () => Navigator.maybePop(context),
          flat: true,
          size: 46,
        ),
      ),
      trailing: tools,
      child: RidingTitles(
        child: Pending(
          view,
          (detail) => Builder(builder: (context) => _page(context, detail)),
          retry: retry,
        ),
      ),
    ),
  );

  Widget _page(BuildContext context, Details detail) {
    final width = MediaQuery.sizeOf(context).width;
    final side = WideRoom.side(width) - UiEdge.page;
    final status = PhoneChrome.statusOf(context);
    final foot = PhoneChrome.clearanceOf(context) + 32;
    final more = beside(detail);
    return LayoutBuilder(
      builder: (context, box) => OverflowBox(
        alignment: Alignment.bottomCenter,
        minHeight: box.maxHeight + status,
        maxHeight: box.maxHeight + status,
        child: ClearTop(
          clock: status,
          child: CustomScrollView(
            controller: scroll,
            slivers: [
              SliverToBoxAdapter(child: SizedBox(height: status + 78)),
              SliverToBoxAdapter(child: _opening(context, detail)),
              const SliverToBoxAdapter(child: SizedBox(height: 40)),
              if (width < WideRoom.columns) ...[
                SliverPadding(
                  padding: EdgeInsets.symmetric(horizontal: side),
                  sliver: chapters(detail),
                ),
                for (final part in more)
                  SliverPadding(
                    padding: const EdgeInsets.only(top: 36),
                    sliver: SliverToBoxAdapter(child: WideRow(part)),
                  ),
              ] else
                SliverPadding(
                  padding: EdgeInsets.symmetric(horizontal: side),
                  sliver: SliverCrossAxisGroup(
                    slivers: [
                      SliverCrossAxisExpanded(
                        flex: 11,
                        sliver: FocusTraversalGroup(child: chapters(detail)),
                      ),
                      const SliverConstrainedCrossAxis(
                        maxExtent: 28,
                        sliver: SliverToBoxAdapter(child: SizedBox.shrink()),
                      ),
                      SliverCrossAxisExpanded(
                        flex: 8,
                        sliver: SliverPadding(
                          padding: const EdgeInsets.only(top: 8),
                          sliver: SliverToBoxAdapter(
                            child: FocusTraversalGroup(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                spacing: 34,
                                children: [
                                  for (final part in more) Measured(part),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              SliverToBoxAdapter(child: SizedBox(height: foot)),
            ],
          ),
        ),
      ),
    );
  }

  Widget _opening(BuildContext context, Details detail) {
    final page = MediaQuery.sizeOf(context);
    final side = WideRoom.side(page.width);
    final height = WideOpening.coverHeight(page) * .96;
    final large = page.width >= 900;
    final known = detail.book;
    final author = known.author ?? detail.writers.firstOrNull;
    final saved = session.readingSpot.value;
    final heard = known.recording?.playable ?? false ? known.recording : null;
    final said = known.recorded && known.percent <= 0
        ? ''
        : HomeOpening.standing(
            context,
            known,
            saved?.book.id == known.id ? saved : null,
          ).where((part) => part != author).join('  ·  ');
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: side),
      child: Row(
        spacing: large ? 52 : 40,
        children: [
          linkedJacket(
            context,
            BookCover(
              session,
              known,
              height,
              lifted: true,
              cut: CoverCut.whole,
              marked: false,
            ),
            key: jacketKey,
          ),
          Expanded(
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 640),
                child: LayoutBuilder(
                  builder: (context, box) => Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Semantics(
                        header: true,
                        child: LargeTitle(
                          WholeWords(
                            known.title,
                            large ? 46 : 38,
                            room: box.maxWidth,
                            weight: FontWeight.w700,
                            tracking: large ? -1.6 : -1.25,
                            height: 1.06,
                            lines: 3,
                          ),
                        ),
                      ),
                      gap(6),
                      if (author != null) _author(context, author),
                      if (said.isNotEmpty)
                        text(
                          said,
                          PhoneText.body.size,
                          tracking: -.35,
                          color: Tones.of(context).coverCaption,
                        ),
                      if (heard case final copy?) RecordedLine(known, copy),
                      if (known.loan case final loan?)
                        text(
                          borrowedUntil(context, loan),
                          PhoneText.body.size,
                          tracking: -.35,
                          color: Tones.of(context).coverCaption,
                        ),
                      gap(20),
                      Transform.translate(
                        offset: const Offset(-UiEdge.page, 0),
                        child: BookSynopsis(
                          detail,
                          whole: whole,
                          showWhole: showWhole,
                        ),
                      ),
                      gap(16),
                      if (detail.opens)
                        PhoneBookActions(
                          session,
                          known,
                          read: () => read(known),
                          listen: () => listen(known),
                        ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _author(BuildContext context, String author) {
    final line = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 4,
      children: [
        Flexible(
          child: text(author, PhoneText.lead.size, tracking: -.4, lines: 1),
        ),
        if (writer != null)
          WpGlyph(Icons.chevron_right, size: 17, color: quiet(context)),
      ],
    );
    return switch (writer) {
      final open? => Press(
        context.words.libraryBookBy(author),
        () => open(author),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 40),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            widthFactor: 1,
            child: line,
          ),
        ),
        radius: UiCorner.small,
        grow: false,
      ),
      null => line,
    };
  }
}
