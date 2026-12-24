import 'opening.dart';
import 'openings/bird_of_paper.dart';
import 'openings/coming_home.dart';
import 'openings/constellation.dart';
import 'openings/first_light.dart';
import 'openings/murmuration.dart';
import 'openings/one_line.dart';
import 'openings/peekaboo.dart';
import 'openings/pop_up_book.dart';
import 'openings/words_take_flight.dart';

const openings = <Opening>[
  WordsTakeFlight(),
  Murmuration(),
  Constellation(),
  OneLine(),
  BirdOfPaper(),
  PopUpBook(),
  Peekaboo(),
  ComingHome(),
  FirstLight(),
];

final openingIds = [for (final opening in openings) opening.id];

Opening openingNamed(String? id) => openings.firstWhere(
  (opening) => opening.id == id,
  orElse: () => openings.first,
);
