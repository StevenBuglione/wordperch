import 'dart:convert';
import 'dart:js_interop';
import 'dart:ui' show FramePhase, FrameTiming;

import 'package:flutter/scheduler.dart';
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:material_ui/material_ui.dart';

import '../../reader/device_style.dart';
import '../../reader/i18n/language.dart';
import '../../ui/adaptive.dart';
import '../../ui/steady_semantics.dart';
import '../../ui/tones.dart';
import 'review.dart';

@JS('wpNotebook')
external set _drive(JSFunction run);
@JS('wpNotebookFrames')
external set _frames(JSFunction read);

void main() {
  SteadyBinding.ensureInitialized();
  final query = Uri.base.queryParameters;
  final review = ReviewState(
    book: query['book'] ?? 'novel',
    part: ReviewPart.values.asNameMap()[query['part']] ?? ReviewPart.whole,
    paper: query['theme'] == 'paper',
    scale: double.tryParse(query['scale'] ?? '') ?? 1,
    still: query['motion'] == 'reduced',
    bare: query.containsKey('bare'),
    language: query['language'] ?? 'en',
  );
  final timings = <FrameTiming>[];
  SchedulerBinding.instance.addTimingsCallback(timings.addAll);
  _drive = ((JSString command) => review.act(command.toDart)).toJS;
  _frames = (() {
    final told = jsonEncode([
      for (final frame in timings)
        [
          frame.buildDuration.inMicroseconds,
          frame.rasterDuration.inMicroseconds,
          frame.timestampInMicroseconds(FramePhase.vsyncStart),
        ],
    ]);
    timings.clear();
    return told.toJS;
  }).toJS;
  runApp(NotebookReview(review));
}

class NotebookReview extends StatelessWidget {
  const NotebookReview(this.review, {super.key});
  final ReviewState review;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: review,
    builder: (context, _) {
      final tones = review.paper ? Tones.paper : Tones.phoneDark;
      return MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: readerTheme(tones, phone: true),
        locale: Locale(review.language),
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          GlobalMaterialLocalizations.delegate,
          GlobalWidgetsLocalizations.delegate,
        ],
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context).copyWith(
            disableAnimations: review.still,
            textScaler: TextScaler.linear(review.scale),
            padding: const EdgeInsets.only(top: 59, bottom: 34),
            viewPadding: const EdgeInsets.only(top: 59, bottom: 34),
          ),
          child: DisplayScope(
            false,
            phoneScreen: true,
            child: ToneScope(tones, child: child!),
          ),
        ),
        home: ReviewPage(review),
      );
    },
  );
}
