import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/corners/middles.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listen_menu.dart';
import 'package:wordperch_playground/reader/listening/heard_book.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/listening_timeline.dart';
import 'package:wordperch_playground/reader/music/reading_music.dart';

class Recording extends ChangeNotifier with HeardBook {
  Recording({this.length = const Duration(minutes: 30), this.stops = true});
  Duration? length;
  final bool stops;
  Duration at = const Duration(minutes: 12);
  final asked = <Object>[];

  @override
  String get title => 'The Night Ferry';
  @override
  String? get author => 'Mara Ellison';
  @override
  String? get readBy => 'Jonah Reed';
  @override
  String? chapterIn(ReaderStrings words) => words.libraryChapter(3);
  @override
  bool playing = false;
  @override
  bool get canPause => playing;
  @override
  bool get preparing => false;
  @override
  String? get error => null;
  @override
  void toggle() {
    playing = !playing;
    notifyListeners();
  }

  @override
  void pause() => playing = false;
  @override
  HeardMoves get moves => HeardMoves.seconds;
  @override
  void skip(int sign) => asked.add(sign);
  @override
  void jump(double seconds) => asked.add(seconds);
  @override
  Object get stretch => 3;
  @override
  Object get moment => at;
  @override
  HeardTime? timeAt([double? share]) {
    final whole = length;
    if (whole == null) return null;
    final gone = share == null ? at : whole * share;
    return (
      share: gone.inMicroseconds / whole.inMicroseconds,
      gone: gone,
      left: whole - gone,
      whole: whole,
    );
  }

  @override
  void seek(double share) => asked.add(share);
  @override
  double rate = 1;
  @override
  List<double> get rates => const [.8, 1, 1.2, 1.5, 1.8, 2, 2.5, 3];
  @override
  void chooseRate(double next) {
    rate = next;
    notifyListeners();
  }

  @override
  int sleep = 0;
  @override
  List<int> get timers => stops ? super.timers : const [0, 15, 30, 60];
  @override
  void setTimer(int choice) => sleep = choice;
  @override
  Future<bool> save() async => true;
  @override
  ReadingMusic? get music => null;
}

Future<void> show(WidgetTester t, Widget child) => t.pumpWidget(
  MaterialApp(
    home: Material(
      child: MediaQuery(
        data: const MediaQueryData(size: Size(402, 874)),
        child: Center(child: SizedBox(width: 360, child: child)),
      ),
    ),
  ),
);

void main() {
  testWidgets('A recording without words uses the same controls', (t) async {
    final book = Recording();
    await show(
      t,
      ListeningControls(
        book,
        title: book.title,
        more: null,
        contents: null,
        short: false,
        gapY: 20,
      ),
    );
    expect(find.text('The Night Ferry'), findsOneWidget);
    expect(find.text('12:00'), findsOneWidget);
    expect(find.text('−18:00'), findsOneWidget);
    await t.tap(find.bySemanticsLabel('Back 15 seconds'));
    await t.tap(find.bySemanticsLabel('Forward 30 seconds'));
    expect(book.asked, [-1, 1]);
    book.chooseRate(2);
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });

  testWidgets('A chapter of unknown length shows no timeline', (t) async {
    final book = Recording(length: null);
    await show(t, ListeningTimeline(book, height: 44, portrait: true));
    expect(find.byType(Slider), findsNothing);
    expect(find.textContaining(':'), findsNothing);
  });

  testWidgets('Speeds and timers are the ones the source offers', (t) async {
    final book = Recording(stops: false);
    await show(t, ListenRate(book));
    await t.tap(find.text('1×'));
    await t.pumpAndSettle();
    expect(find.text('3.0×'), findsOneWidget);
    await t.tap(find.text('3.0×'));
    await t.pumpAndSettle();
    expect(book.rate, 3);

    late BuildContext anchor;
    await show(
      t,
      Builder(
        builder: (context) {
          anchor = context;
          return const SizedBox();
        },
      ),
    );
    final rows = listenRows(anchor, book, book.title).rows;
    expect(rows, hasLength(1), reason: 'a recording has no voice to choose');
    final timers = rows.single.submenu!.map((row) => row!.label);
    expect(timers, isNot(contains(anchor.words.readerListenEndOfChapter)));
    expect(timers, hasLength(4));
  });
}
