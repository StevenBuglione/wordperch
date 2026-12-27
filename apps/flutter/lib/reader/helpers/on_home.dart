import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/helpers.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'page.dart';
import 'parts.dart';
import 'preview_page.dart';

class HelperShelf extends StatelessWidget {
  const HelperShelf(this.session, this.helper, this.open, {super.key});
  final LibrarySession session;
  final HomeHelper helper;
  final ValueChanged<CatalogBook> open;

  void _page(BuildContext context) => unawaited(
    pushHelper<void>(context, HelperPage(session, helper.id, open)),
  );

  void _book(BuildContext context, HelperBook book) => unawaited(
    openHelperBook(context, session, book.id, read: false, open: open),
  );

  @override
  Widget build(BuildContext context) {
    final card = helper.card;
    return Padding(
      padding: const EdgeInsets.only(top: 46),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          FrontHeading(helper.name_, open: () => _page(context)),
          if (card.quote case final quote?)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
              child: Press(
                [quote.text, ?quote.book?.title].join(', '),
                () => switch (quote.book) {
                  final book? => _book(context, book),
                  null => _page(context),
                },
                SizedBox(
                  width: double.infinity,
                  child: HelperQuoteFace(quote.text, quote.book),
                ),
                radius: UiCorner.group,
                grow: false,
              ),
            )
          else if (card.books.isNotEmpty)
            HelperCovers(
              session,
              card.books,
              (book) => _book(context, book),
              height: 168,
              named: true,
              keep: ('home', helper.id),
            )
          else if (card.empty case final words?)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
              child: text(
                words,
                PhoneText.body.size,
                height: 1.35,
                color: quiet(context),
              ),
            ),
        ],
      ),
    );
  }
}

class HelperOffer extends StatefulWidget {
  const HelperOffer(this.session, this.open, {this.book, super.key});
  final LibrarySession session;
  final CatalogBook? book;
  final ValueChanged<CatalogBook> open;

  @override
  State<HelperOffer> createState() => _HelperOfferState();
}

class _HelperOfferState extends State<HelperOffer> {
  bool _closed = false;

  void _close() {
    setState(() => _closed = true);
    unawaited(widget.session.helpers.closeOffer().catchError((_) {}));
  }

  void _look() => unawaited(
    pushHelper<void>(
      context,
      HelperPreviewPage(widget.session, 'sunday-pick', widget.open),
    ),
  );

  @override
  Widget build(BuildContext context) {
    if (_closed) return const SizedBox.shrink();
    final words = context.words;
    final tone = Tones.of(context);
    final wide = displayOf(context).abreast;
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 46, UiEdge.page, 0),
      child: Stack(
        children: [
          FrontPanel(
            [words.helpersDoorAsk, words.helpersDoorNote].join(', '),
            _look,
            padding: wide
                ? const EdgeInsets.fromLTRB(18, 16, 56, 16)
                : const EdgeInsets.fromLTRB(20, 20, 56, 20),
            child: Row(
              crossAxisAlignment: wide
                  ? CrossAxisAlignment.center
                  : CrossAxisAlignment.start,
              spacing: 18,
              children: [
                if (widget.book case final book? when !largeText(context))
                  SeatedCover(
                    widget.session,
                    CoverRef.of(book),
                    wide ? 64 : 112,
                  ),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 6,
                    children: [
                      text(
                        words.helpersDoorAsk,
                        PhoneText.lead.size,
                        weight: FontWeight.w700,
                        tracking: -.5,
                        height: 1.18,
                      ),
                      text(
                        words.helpersDoorNote,
                        PhoneText.second.size,
                        tracking: -.2,
                        height: 1.3,
                        color: tone.secondary,
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          PositionedDirectional(
            top: 6,
            end: 6,
            child: Press(
              words.helpersDoorClose,
              _close,
              SizedBox.square(
                dimension: 44,
                child: Center(
                  child: WpGlyph(
                    Icons.close_rounded,
                    size: 20,
                    color: tone.secondary,
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
