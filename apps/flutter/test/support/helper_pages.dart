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

const _all = [
  'sunday-pick',
  'morning-line',
  'nearly-done',
  'reading-order',
  'writers-i-like',
  'keep-finished',
  'reading-diary',
];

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
  _helpers('A collection to choose', const [], open: 'Read in order'),
  _helpers(
    'A collection chosen',
    const [],
    open: 'Read in order',
    then: ['Rainy days, 6 books'],
  ),
  _helpers('New books to notice', const [], open: 'More by writers'),
  _helpers('A reading order', _all, open: 'Read in order'),
  _helpers('A finished shelf', const [], open: 'Keep what I finish'),
  _helpers('A collection it fills', _all, open: 'Keep what I finish'),
  _helpers('A diary to keep', const [], open: 'Reading diary'),
  _helpers('A reading diary', _all, open: 'Reading diary'),
  _helpers('Writers to follow', _all, open: 'More by writers'),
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
