import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/news.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../inbox.dart' show fromAccount;
import '../library_session.dart';
import '../shelves.dart';
import 'panes.dart';
import 'rows.dart';

const _forTheRoom = {'book', 'books', 'xray'};

class CouchNews extends StatefulWidget {
  const CouchNews(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;

  @override
  State<CouchNews> createState() => _CouchNewsState();
}

class _CouchNewsState extends State<CouchNews> {
  late Future<List<News>> _news = _load();

  Future<List<News>> _load() async => [
    for (final item in await widget.session.account.inbox())
      if (_forTheRoom.contains(item.kind)) item,
  ];

  @override
  Widget build(BuildContext context) => Scaffold(
    body: SafeArea(
      bottom: false,
      child: Pending(
        _news,
        _page,
        retry: () => setState(() => _news = _load()),
      ),
    ),
  );

  Widget _page(List<News> news) {
    final words = context.words;
    if (news.isEmpty) {
      return CouchNote(words.libraryInboxNothingNew, words.couchNewsNone);
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              couchTitle(words.couchNews),
              gap(24),
              text(
                words.couchNewsNote,
                CouchText.small,
                color: muted,
                height: 1.45,
              ),
            ],
          ),
        ),
        const SizedBox(width: 110),
        SizedBox(
          width: 940,
          child: ListView(
            padding: EdgeInsets.only(
              top: 52,
              bottom: CouchScroll.foot(context),
            ),
            children: [
              for (final (i, item) in news.indexed) _row(item, first: i == 0),
            ],
          ),
        ),
      ],
    );
  }

  Widget _row(News item, {required bool first}) {
    final words = context.words;
    final day = MaterialLocalizations.of(
      context,
    ).formatMediumDate(DateTime.fromMillisecondsSinceEpoch(item.at * 1000));
    final detail = [if (item.body.isNotEmpty) item.body, day].join('  ·  ');
    if (item.book case final id?) {
      return CouchRow(
        item.title,
        () => unawaited(fromAccount(context, widget.session, id, widget.open)),
        detail: detail,
        value: item.unread ? words.couchNewsUnread : null,
        trailing: Icons.chevron_right,
        first: first,
      );
    }
    return ReadStep(
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 5,
        children: [
          text(item.title, CouchText.body, weight: FontWeight.w600, lines: 2),
          text(detail, CouchText.small, color: muted, lines: 2),
        ],
      ),
      first: first,
    );
  }
}
