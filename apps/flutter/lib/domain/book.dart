class Book {
  const Book(
    this.title,
    this.author,
    this.genre,
    this.year,
    this.summary,
    this.line, [
    this.series,
    this.volume,
  ]);
  final String title, author, genre, summary, line;
  final int year;
  final String? series;
  final int? volume;
}
