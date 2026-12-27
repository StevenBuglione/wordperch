import 'api.dart';

typedef WhichReading = ({int? known, bool begins});

const anyReading = (known: null, begins: false);

const beganHeader = 'WordPerch-Reading-Began',
    beginsHeader = 'WordPerch-New-Reading',
    finishedHeader = 'WordPerch-Finished-At';

WhichReading readingIn(Json kept) =>
    (known: kept['placeReading'] as int?, begins: kept['placeBegins'] == true);

extension PlaceReading on WhichReading {
  bool isOver(int? began, {required int revision}) =>
      began != null &&
      switch (known) {
        final known? => began > known,
        null => revision > 0 && revision < began,
      };

  WhichReading get begun => (known: known, begins: true);
  WhichReading saved(int? began) => (known: began ?? known, begins: false);
  WhichReading after(
    int? began, {
    required int revision,
    required bool begins,
  }) => (
    known: began == null || began <= revision
        ? began ?? known
        : begins
        ? revision
        : known,
    begins: this.begins && !begins,
  );
  WhichReading joining(int? began) => (known: began ?? known, begins: begins);

  Json get kept => {'placeReading': ?known, if (begins) 'placeBegins': true};

  Map<String, String> get headers => {
    if (known case final known?) beganHeader: '$known',
    if (begins) beginsHeader: 'true',
  };
}

extension BeganReading on Reply {
  int? get began => int.tryParse(headers[beganHeader.toLowerCase()] ?? '');
}
