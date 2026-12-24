import '../../../domain/stage_event.dart';
import '../../../ui/a2ui/stage_catalog.dart';

typedef Cue = ({
  String surface,
  String kind,
  StageSource source,
  String plain,
  int? chapter,
  String? quote,
  String? from,
  StagePlace? place,
  Map<String, Object?> data,
});

Cue cue(
  String surface,
  String kind,
  String plain,
  Map<String, Object?> data, {
  StageSource source = StageSource.known,
  int? chapter,
  String? quote,
  String? from,
  StagePlace? place,
}) => (
  surface: surface,
  kind: kind,
  source: source,
  plain: plain,
  chapter: chapter,
  quote: quote,
  from: from,
  place: place,
  data: data,
);

class Beat {
  const Beat(
    this.said, {
    this.asked,
    this.touch,
    this.reads = const [],
    this.then,
    this.free = true,
    this.think = 900,
    this.cut,
    this.readsOn = false,
  });
  final String said;
  final String? asked;
  final String? touch;
  final List<int> reads;
  final String? then;
  final bool free, readsOn;
  final int think;
  final String? cut;
}

class StageScript {
  const StageScript({
    required this.title,
    required this.book,
    required this.cues,
    required this.beats,
    this.known = const {},
    this.turns = false,
    this.reached = const {},
  });
  final String title, book;
  final bool turns;
  final Map<String, Object?> reached;
  final Map<String, Cue> cues;
  final List<Beat> beats;
  final Map<String, (String, Cue)> known;
}

typedef Step = ({int at, int after, StageEvent? event});
typedef Reading = ({String text, List<Step> steps});

StageEvent eventOf(Cue cue, int answer, int at, {bool failed = false}) =>
    StageEvent(
      answer: answer,
      at: at,
      surface: cue.surface,
      plain: cue.plain,
      source: cue.source,
      chapter: cue.chapter,
      quote: cue.quote,
      from: cue.from,
      place: cue.place,
      failed: failed,
      messages: failed
          ? const []
          : [
              {
                'version': '1.0',
                'createSurface': {
                  'surfaceId': cue.surface,
                  'catalogId': stageCatalogId,
                  'components': [stageRoot(cue.kind)],
                  'dataModel': cue.data,
                },
              },
            ],
    );

final _mark = RegExp(r'\[\[(.+?)\]\]');

Reading readingOf(Map<String, Cue> cues, String said, int answer) {
  final text = StringBuffer();
  final steps = <Step>[];
  var from = 0;
  for (final match in _mark.allMatches(said)) {
    text.write(said.substring(from, match.start));
    from = match.end;
    final at = text.length;
    final parts = match[1]!.split(' ');
    StageEvent plain({bool looks = false, int? chapter}) => StageEvent(
      answer: answer,
      at: at,
      surface: '',
      plain: '',
      searching: looks,
      looking: chapter,
      expected: !looks,
    );
    steps.add(switch (parts) {
      ['wait', final time] => (at: at, after: int.parse(time), event: null),
      ['read', final chapter] => (
        at: at,
        after: 0,
        event: plain(looks: true, chapter: int.parse(chapter)),
      ),
      ['found'] => (at: at, after: 0, event: plain(looks: true)),
      ['expect'] => (at: at, after: 0, event: plain()),
      ['leave', final surface] => (
        at: at,
        after: 0,
        event: StageEvent(
          answer: answer,
          at: at,
          surface: surface,
          plain: '',
          messages: [
            {
              'version': '1.0',
              'deleteSurface': {'surfaceId': surface},
            },
          ],
        ),
      ),
      ['fail', final name] => (
        at: at,
        after: 0,
        event: eventOf(cues[name]!, answer, at, failed: true),
      ),
      ['late', final time, final name] => (
        at: at,
        after: -int.parse(time),
        event: eventOf(cues[name]!, answer, at),
      ),
      [final name] => (
        at: at,
        after: 0,
        event: eventOf(cues[name]!, answer, at),
      ),
      _ => throw StateError('Unknown mark ${match[0]}'),
    });
  }
  text.write(said.substring(from));
  return (text: '$text', steps: steps);
}
