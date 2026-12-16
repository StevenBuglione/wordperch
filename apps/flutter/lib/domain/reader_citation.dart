import 'text_anchor.dart';

/// A TV only receives this quotation for this navigation. A different passage
/// or offset must never silently move the highlight to a similar sentence.
class ReaderCitation {
  const ReaderCitation(this.book, this.anchor, this.quote, {this.end});
  final String book, anchor, quote;
  final int? end;
  ReadRange? match(String id, String href, int at, String text) {
    if (book != id ||
        href.trim().isEmpty ||
        anchor != '$href#$at' ||
        quote.trim().isEmpty) {
      return null;
    }
    final stop = at + quote.length;
    if ((end != null && stop != end) ||
        !validOffsets(text, at, stop) ||
        quote.codeUnitAt(0) & 0xfc00 == 0xdc00 ||
        quote.codeUnitAt(quote.length - 1) & 0xfc00 == 0xd800 ||
        !text.startsWith(quote, at)) {
      return null;
    }
    return (start: at, end: stop);
  }
}
