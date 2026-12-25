import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../artwork.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'desk.dart';

class StartOnTv extends StatefulWidget {
  const StartOnTv(this.session, this.desk, {super.key});
  final LibrarySession session;
  final RemoteDesk desk;
  @override
  State<StartOnTv> createState() => _StartOnTvState();
}

class _StartOnTvState extends State<StartOnTv> {
  static const _cover = 150.0, _most = 6;
  List<CatalogBook> _books = const [];
  String? _asked;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    try {
      final home = await widget.session.home;
      final seen = <String>{};
      final books = [
        for (final book in [?home.featured, ...home.reading])
          if (seen.add(book.id)) book,
      ];
      if (mounted) setState(() => _books = books.take(_most).toList());
    } on Object catch (_) {}
  }

  Future<void> _read(CatalogBook book) async {
    final tv = widget.desk.now;
    if (tv == null || _asked != null) return;
    Haptics.open();
    setState(() => _asked = book.id);
    try {
      await readOnTv(widget.session, tv, book);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (mounted) setState(() => _asked = null);
  }

  @override
  Widget build(BuildContext context) {
    if (_books.isEmpty) return const SizedBox.shrink();
    return SizedBox(
      height: _cover + 12,
      child: ListView.separated(
        scrollDirection: Axis.horizontal,
        shrinkWrap: true,
        padding: const EdgeInsets.symmetric(horizontal: 26),
        itemCount: _books.length,
        separatorBuilder: (_, _) => const SizedBox(width: 16),
        itemBuilder: (context, i) {
          final book = _books[i];
          return AnimatedOpacity(
            opacity: _asked == null || _asked == book.id ? 1 : .4,
            duration: motion(context, 140),
            child: Press(
              '${context.words.libraryMenuReadOn(widget.desk.now?.name ?? '')}. ${book.title}',
              () => unawaited(_read(book)),
              Align(
                alignment: Alignment.topCenter,
                child: BookCover(
                  widget.session,
                  book,
                  _cover,
                  cut: CoverCut.seated,
                ),
              ),
              radius: 8,
            ),
          );
        },
      ),
    );
  }
}
