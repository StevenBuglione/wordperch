// Fictional review responses. The presenter and keyboard both use these turns.
enum Example {
  recap(
    "Catch me up before I read on.",
    "The map",
    "Elin taught Mara to read the tide lines. Each mark gave her an hour.",
  ),
  watch(
    "What happened at the gate?",
    "An extra hour",
    "The bell had rung. Jory was free to go, but he stayed to guard the crossing.",
  ),
  hand(
    "Where did I stop?",
    "The handoff",
    "Mara put the key in Jory’s hand. Now the tide is coming in.",
  ),
  why(
    "Why did Mara trust Jory?",
    "Mara and the key",
    "Jory stayed at the gate an hour past his watch. He could have left. Giving him the key was Mara’s way of showing that she noticed.",
  ),
  bond(
    "What about her mother?",
    "Two kinds of trust",
    "Elin taught Mara how to read the water. Jory showed her she could count on him. At the gate, she needs both.",
  ),
  time(
    "When did that change?",
    "How trust grew",
    "Follow the promise from Elin’s first lesson to the moment Mara hands over the key.",
  ),
  whatIf(
    "What if Jory had left?",
    "An unguarded gate",
    "Mara might have kept the key and missed the crossing. This is one possible reading, outside the story.",
  ),
  discover(
    "How does the sea shape the stories in my library?",
    "Across your library",
    "In one book the tide sets a deadline. In another, a lighthouse calls someone home. Read the science behind both in A World of Tides.",
  ),
  compare(
    "Compare how the two books use tides.",
    "Two ways to read the tide",
    "Mara uses the tide as a clock. Cal West explains the forces behind that clock. One book gives us a deadline, the other a cause.",
  ),
  quiz(
    "Test me on the difference.",
    "Quick check",
    "Which book explains why the water level changes?",
  ),
  guide(
    "Make me a study guide.",
    "Reading the tide",
    "Use these two passages to connect the science to the story.",
  ),
  wait(
    "How can I remember this idea?",
    "Finding a connection",
    "Checking the attached passage…",
  ),
  offline(
    "How can I remember this idea?",
    "Connection interrupted",
    "Your question and attachment are still here. Retry when you’re ready.",
  ),
  result(
    "How can I remember this idea?",
    "A memory cue",
    "Pair a detail with a question. For each tide line, ask “How much time is left?” Then close the book and try to recall the answer.",
  ),
  clips(
    "How should I study this?",
    "Your selection",
    "Try explaining the selection in one sentence. Then look back and find the detail that best supports your explanation.",
  ),
  free(
    "Help me remember more of what I read.",
    "Remembering what you read",
    "After a chapter, close the book and explain one idea in your own words. Tomorrow, try recalling it before you look back.",
  );

  const Example(this.prompt, this.title, this.answer);
  final String prompt, title, answer;
  bool get recapStep => index <= Example.hand.index;
  bool get interactive =>
      index >= Example.bond.index && index <= Example.guide.index;
  bool get pending => this == Example.wait || this == Example.offline;
}
