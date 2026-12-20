import 'dart:convert';
import 'dart:io';

import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/studio/catalog.dart';
import 'package:wordperch_playground/studio/owner_review.dart';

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
