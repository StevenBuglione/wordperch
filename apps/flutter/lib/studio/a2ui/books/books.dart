import '../../../ui/cards/jacket.dart';
import 'farmer.dart';
import 'origin.dart';
import 'pack.dart';
import 'pride.dart';

final bookPacks = <BookPack>[
  BookPack(
    id: 'pride',
    title: 'Pride and Prejudice',
    author: 'Jane Austen',
    cover: '${Jacket.paint}Pride and Prejudice|Jane Austen|rust',
    place: 20,
    tint: 'crimson',
    answers: prideAnswers,
  ),
  BookPack(
    id: 'origin',
    title: 'On the Origin of Species',
    author: 'Charles Darwin',
    cover: '${Jacket.paint}On the Origin of Species|Charles Darwin|forest',
    place: 6,
    tint: 'meadow',
    answers: originAnswers,
  ),
  BookPack(
    id: 'farmer',
    title: 'The Boston Cooking-School Cook Book',
    author: 'Fannie Merritt Farmer',
    cover: '${Jacket.paint}Boston Cooking-School Cook Book|Fannie Farmer|gold',
    place: 5,
    tint: 'crimson',
    answers: farmerAnswers,
  ),
];
