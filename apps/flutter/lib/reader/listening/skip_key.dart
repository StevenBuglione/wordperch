import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import 'heard_book.dart';

typedef SkipKey = ({String label, WpSymbol? symbol});

SkipKey skipKey(ReaderStrings words, HeardMoves moves, {required bool ahead}) =>
    switch ((moves, ahead)) {
      (HeardMoves.sentences, false) => (
        label: words.clientPreviousSentence,
        symbol: null,
      ),
      (HeardMoves.sentences, true) => (
        label: words.clientNextSentence,
        symbol: null,
      ),
      (HeardMoves.seconds, false) => (
        label: words.remoteBackSeconds,
        symbol: WpSymbol.back15,
      ),
      (HeardMoves.seconds, true) => (
        label: words.listenAheadSeconds,
        symbol: WpSymbol.ahead30,
      ),
    };
