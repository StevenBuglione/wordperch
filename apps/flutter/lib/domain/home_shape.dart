class HomeShape {
  const HomeShape({this.book = true, this.catchUp = true, this.shelves = 2});

  final bool book, catchUp;
  final int shelves;

  static const most = 3;

  static HomeShape? read(String? stored) {
    final parts = stored?.split(',');
    if (parts == null || parts.length != 3) return null;
    final shelves = int.tryParse(parts[2]);
    if (shelves == null || shelves < 0) return null;
    return HomeShape(
      book: parts[0] == '1',
      catchUp: parts[1] == '1',
      shelves: shelves > most ? most : shelves,
    );
  }

  bool get empty => !book && shelves == 0;

  String get stored =>
      '${book ? 1 : 0},${catchUp ? 1 : 0},${shelves > most ? most : shelves}';
}
