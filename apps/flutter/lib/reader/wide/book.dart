import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../kit.dart';
import '../../ui/riding_title.dart';
import '../artwork.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../primary_bar.dart';
import 'book_page.dart';
import 'frame.dart';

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
    required this.notes,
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
  final VoidCallback retry, showWhole, notes;
  final bool whole;
  final Key? jacketKey;

  static const _above = 78.0;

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
          (detail) => Builder(
            builder: (context) => WideBookPage(
              session,
              detail,
              scroll: scroll,
              status: PhoneChrome.statusOf(context),
              above: _above,
              below: PhoneChrome.clearanceOf(context) + 32,
              chapters: chapters,
              beside: beside,
              read: read,
              listen: listen,
              notes: notes,
              whole: whole,
              showWhole: showWhole,
              writer: writer,
              jacketKey: jacketKey,
            ),
          ),
          waiting: WideBookWaiting(
            session,
            book,
            above: _above,
            jacketKey: jacketKey,
          ),
          retry: retry,
        ),
      ),
    ),
  );
}
