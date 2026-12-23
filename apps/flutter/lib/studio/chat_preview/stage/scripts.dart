import 'candle.dart';
import 'elephants.dart';
import 'orchard.dart';
import 'river.dart';
import 'script.dart';

final stageScripts = <String, StageScript>{
  'tomas': orchardScript,
  'line': lineScript,
  'crossing': crossingScript,
  'elephants': elephantScript,
  'candle': candleScript,
  'plain': plainScript,
  'slow': slowScript,
};
