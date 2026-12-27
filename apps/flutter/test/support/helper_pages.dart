import 'package:wordperch_playground/reader/helpers/list_page.dart';

import 'helpers.dart';
import 'phone_pages.dart';

PhonePage _helpers(
  String name,
  List<String> kept, {
  String? open,
  List<String> then = const [],
  bool loses = false,
}) => PhonePage(name, (tour) async {
  deviceIn(tour.tester, 'America/New_York');
  final helpers = tour.library.helpers;
  for (final example in kept) {
    helpers.keep(example);
  }
  helpers.loses = loses;
  tour.start(openHelpers(tour.context, tour.session));
  await tour.settle();
  if (open != null) await tour.tapStarting(open);
  await tour.steps(then);
});

const _all = ['sunday-pick', 'morning-line', 'nearly-done'];

final helperPages = [
  _helpers('Helpers to try', const []),
  _helpers('Your helpers', _all),
  _helpers('A helper to keep', const [], open: 'Sunday pick'),
  _helpers(
    'A word of a helper',
    const [],
    open: 'Sunday pick',
    then: ['Which day: Sunday'],
  ),
  _helpers('A Sunday pick', _all, open: 'Sunday pick'),
  _helpers('A line for the morning', _all, open: 'A line'),
  _helpers('Nearly done', _all, open: 'Nearly done'),
  _helpers('A waiting helper', _all, open: 'Sunday pick', loses: true),
  _helpers(
    'A helper’s changes',
    _all,
    open: 'Sunday pick',
    then: ['Pick another', 'Changes'],
  ),
  _helpers('Remove a helper', _all, open: 'Sunday pick', then: ['Remove']),
];
