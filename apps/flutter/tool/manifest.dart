import 'dart:convert';
import 'dart:io';

import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/studio/appearance_review.dart';
import 'package:wordperch_playground/studio/book_review.dart';
import 'package:wordperch_playground/studio/catalog.dart';
import 'package:wordperch_playground/studio/chapter_journey.dart';
import 'package:wordperch_playground/studio/owner_review.dart';
import 'package:wordperch_playground/studio/question_review.dart';
import 'package:wordperch_playground/studio/settings_review.dart';
import 'package:wordperch_playground/studio/study_review.dart';
import 'package:wordperch_playground/studio/tablet_review.dart';
import 'package:wordperch_playground/studio/voice_review.dart';
import 'package:wordperch_playground/studio/writing_review.dart';

void main() {
  stdout.writeln(
    jsonEncode({
      'displays': {
        for (final d in Display.values) d.name: [d.label, d.w, d.h],
      },
      'scenes': {
        for (final s in scenes.entries) s.key: [s.value.$1, s.value.$2],
      },
      'states': states,
      'reviewLayouts': reviewLayouts,
      'touchTours': [
        for (final d in Display.values)
          if (d.touchTools) d.name,
      ],
      'landscapeNavigation': [
        for (final step in landscapeNavigation) [step.$1, step.$2, step.$5],
      ],
      'tabletReview': {
        for (final item in tabletReview.entries)
          item.key: [
            for (final step in item.value) [step.$1, step.$2, step.$5],
          ],
      },
      'appearanceReview': [
        for (final step in appearanceReview) [step.$1, step.$2, step.$5],
      ],
      'focusPace': [
        for (final step in focusPaceReview) [step.$1, step.$2],
      ],
      'focusStyle': [
        for (final step in focusStyleReview) [step.$1, step.$2],
      ],
      'focusReview': [
        for (final step in focusReview) [step.$1, step.$2, step.$5],
      ],
      'chapterJourney': [
        for (final step in chapterJourney) [step.$1, step.$2, step.$5],
      ],
      'phoneJourney': [
        for (final step in phoneJourney) [step.$1, step.$2, step.$5],
      ],
      'printReview': [
        for (final step in printReview) [step.$1, step.$2],
      ],
      'connectionReview': [
        for (final step in connectionReview) [step.$1, step.$2, step.$5],
      ],
      'accessReview': [
        for (final step in accessReview) [step.$1, step.$2, 'before:signin'],
      ],
      'voiceReview': [
        for (final step in voiceReview) [step.$1, step.$2, step.$5],
      ],
      'writingReview': [
        for (final step in writingReview) [step.$1, step.$2, step.$5],
      ],
      'studyReview': [
        for (final step in studyReview) [step.$1, step.$2, step.$5],
      ],
      'questionReview': [
        for (final step in questionReview) [step.$1, step.$2, step.$5],
      ],
      'passageReview': [
        for (final step in passageReview) [step.$1, step.$2, step.$5],
      ],
      'catalogueReview': [
        for (final step in catalogueReview) [step.$1, step.$2, step.$5],
      ],
      'discoveryReview': [
        for (final step in discoveryReview) [step.$1, step.$2, step.$5],
      ],
      'phoneBookReview': [
        for (final step in phoneBookReview) [step.$1, step.$2, step.$5],
      ],
      'bookReview': [
        for (final step in bookReview) [step.$1, step.$2, step.$5],
      ],
      'formReview': [
        for (final step in formReview) [step.id, step.label],
      ],
      'settingsReview': [
        for (final step in settingsReview) [step.id, step.label],
      ],
      'serverReview': [
        for (final step in serverReview) [step.id, step.label, step.scene],
      ],
      'ownerReview': [
        for (final step in ownerReview) [step.id, step.label, step.scene],
      ],
      'privateJourneys': privateJourneys.toList(),
      'journeys': {
        for (final j in journeys.entries)
          j.key: [for (final step in j.value) step.$1],
      },
    }),
  );
}
