import 'package:material_ui/material_ui.dart';

import '../../data/discovery.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_notice.dart';
import '../library_session.dart';
import '../looks_again.dart';
import '../phone_chrome.dart';

class EmptyNotebook extends StatelessWidget {
  const EmptyNotebook(
    this.session, {
    required this.create,
    required this.library,
    required this.hasBook,
    super.key,
  });
  final LibrarySession session;
  final VoidCallback? create, library;
  final bool hasBook;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), w = context.words, tv = d.couch;
    final width = d.short
        ? 52.0
        : tv
        ? 145.0
        : 88.0;
    return FutureBuilder<Discovery>(
      future: session.home,
      builder: (context, s) {
        final home = s.data;
        if (!hasBook && home != null && !home.hasBooks) {
          return Center(
            child: SingleChildScrollView(
              padding: EdgeInsets.fromLTRB(
                8,
                12,
                8,
                88 + PhoneChrome.clearanceOf(context),
              ),
              child: LooksAgain(
                arriving: session.offline ? null : session.arriving,
                shown: home.titles.length,
                look: session.lookAgain,
                child: LibraryNotice(session, home: home),
              ),
            ),
          );
        }
        final ids = <String>{};
        final books = [
          ?home?.featured,
          ...?home?.reading,
          ...?home?.titles,
        ].where((b) => ids.add(b.id)).take(3).toList();
        return SingleChildScrollView(
          padding: EdgeInsets.only(
            top: d.short
                ? 4
                : tv
                ? 72
                : 22,
            bottom: 20 + PhoneChrome.clearanceOf(context),
          ),
          child: Column(
            spacing: d.short
                ? 10
                : tv
                ? 28
                : 18,
            children: [
              if (books.isNotEmpty)
                SizedBox(
                  height: d.short
                      ? 94
                      : tv
                      ? 248
                      : 154,
                  child: Stack(
                    alignment: Alignment.center,
                    clipBehavior: Clip.none,
                    children: [
                      for (int i = books.length - 1; i >= 0; i--)
                        Transform.translate(
                          offset: Offset(
                            i == 0 ? 0 : width * (i == 1 ? -.76 : .76),
                            i == 0 ? 0 : 9,
                          ),
                          child: Transform.rotate(
                            angle: i == 0
                                ? 0
                                : i == 1
                                ? -.192
                                : .192,
                            child: BookCover(
                              session,
                              books[i],
                              width * 1.5,
                              lifted: true,
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              text(
                w.notesEmptyTitle,
                tv ? 44 : 29,
                label: true,
                phone: PhoneText.title,
              ),
              ConstrainedBox(
                constraints: BoxConstraints(maxWidth: tv ? 760 : 374),
                child: text(
                  create != null ? w.notesEmptyWrite : w.notesEmptyTv,
                  tv ? 26 : 16,
                  color: muted,
                  height: 1.45,
                  align: TextAlign.center,
                  phone: PhoneText.second,
                ),
              ),
              if (create != null)
                action(
                  hasBook ? w.notesNewNote : w.notesChooseBook,
                  Icons.menu_book_outlined,
                  create!,
                  primary: true,
                )
              else if (library != null)
                action(
                  w.notesBrowseLibrary,
                  Icons.local_library_outlined,
                  library!,
                  primary: true,
                  tv: tv,
                ),
            ],
          ),
        );
      },
    );
  }
}
