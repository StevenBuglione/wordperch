# Prompts for A2UI card data

This is the prompt behind the preview's book data in `apps/flutter/lib/studio/a2ui/books` ([#312](https://github.com/StevenBuglione/wordperch/issues/312)). It is a prototype. The shipping prompt will be generated from the card catalog.

Replace `BOOK` and `PLACE`, which is the reader's last finished chapter. The preview data came from ChatGPT on December 22, 2026, working from memory. The prompt was sent in parts because a chat message can't exceed 2,000 characters. This version combines those parts and includes later corrections. It hasn't been sent as one message.

What the trial showed:

- Give the model the book's text and check each fact against it. Two place details for *Pride and Prejudice* were wrong.
- Ask for one to three cards at a time.
- Say what the picture will show. The recipe drew whole eggs until the prompt asked for the result of each step.

```text
You write the data for picture cards in a reading app. The app draws everything itself, so you only describe. Reply with ONE JSON object and nothing else: no code fence, no notes, no line breaks inside strings, straight double quotes for JSON and curly quotes inside text.

Book: BOOK. The reader has finished chapter PLACE. Never reveal anything after it.

Shape: {"book":{"title":"","author":"","place":n,"cover":"sea|gold|plum|rust|forest"},"cards":{...}}
Use only the cards that truly suit THIS book, and leave out the rest. Possible cards:
"landscape": {"chapters":[{"name":"","note":"max 7 words","size":0.3-0.9 for how intense it is}] up to PLACE,"lights":[{"chapter":n,"at":0-1,"text":"a moment worth returning to"}] 4 to 6,"threads":[{"name":"","hits":[{"chapter":n,"at":0-1,"text":""}]}] 2 or 3 themes to follow}
"lift": one short scene built up line by line: {"heading":"","lines":[4 or 5 of {"say":"plain retelling of this moment in your own words, max 18 words","note":"what to notice, max 14 words"}],"scene":SCENE with one beat per line}
"recap": {"pages":[4 of {"title":"max 5 words","chapters":"Chapters 1 to 3","text":"max 30 words","scene":SCENE}]}
"journey": only if real places on Earth matter: {"stops":[{"name":"","note":"","lat":n,"lon":n,"chapter":n}] 3 to 7}
"theory": only if the reader can still guess something: {"theory":"max 8 words","clues":[4 or 5 of {"id":"","thing":THING,"chapter":n,"text":"max 14 words"}],"verdict":"what the book has shown by now, max 25 words"}
"model": only if the book explains how something works: {"title":"a question","line":"max 28 words","kind":"select (a trait shifts because some survive) | spread (passes from one to the next) | balance (two groups feed on each other) | grow (it multiplies) | flow (fills and drains)","scene":SCENE without people,"thing":THING,"rival":THING for balance,"unit":"what one round is","steps":8-14,"fromColor":COLOR,"toColor":COLOR,"ask":"what to predict, about the final level","low":"word","high":"word","why":"max 25 words","dials":[2 of {"label":"","low":"","high":"","value":0-1}] where the dials mean, in order: select = the target trait, how varied they are; spread = how catching, how many resist; balance = how fast the first group breeds, how much the second eats; grow = growth rate, starting amount; flow = inflow, outflow}
"cook": only for cookbooks: {"title":"","serves":n,"ingredients":[4 to 8 of {"name":"","color":COLOR,"shape":"liquid|slice|round|bead|leaf|grain|soft","amount":0.2-1 how much of the pan it fills}],"steps":[4 to 6 of {"name":"one verb","text":"max 24 words, with amounts in braces like {200} g","vessel":"pot|pan|tray|bowl","in":[names of ingredients now in the vessel],"minutes":0 or the time to wait,"heat":0-1}]}. When things are blended or cooked into something new, add the result as its own ingredient and list that instead.
"quiz": {"questions":[3 of {"question":"","options":[4],"answer":0-3,"note":"max 22 words"}]}
"mood": 3 places in the book with strong atmosphere: {"passages":[{"text":"describe it in your own words, max 30 words","source":"Chapter n","scene":SCENE}]}

SCENE = {"place":PLACE,"hour":"dawn|day|dusk|night","weather":"clear|cloud|rain|storm|snow|fog|wind","mood":"calm|warm|tense|sad|eerie|joyful","sky":"bare" for no sun or moon,"people":[0 to 4 of {"id":"","at":0-100 left to right,"pose":"stand|walk|sit|kneel|lie|reach|think|bow","wears":"simple|suit|coat|dress|robe|apron|uniform","hair":"short|long|bun|bald|hat|hood|cap|beard","color":COLOR of clothes,"facing":"left" or leave out for right,"child":true if a child,"on":"id of a horse or seat, instead of at","depth":"far" if in the background,"holds":THING,"enters":beat number they first appear,"leaves":beat number they go}],"things":[0 to 5 of {"id":"","kind":THING,"at":0-100,"on":"id of a table, desk or rock it rests on","color":COLOR,"depth":"far","size":0.5-1.5}],"beats":[{"focus":"id to move the camera to, or empty"}] only for lift}
Keep people at least 18 apart. Beats are counted from 0. Someone sitting needs a chair or rock at the same spot.
PLACE = field hills garden forest mountain river shore sea desert village city street castle cave space room study kitchen hall church cellar workshop theatre train cabin
COLOR = red rose orange gold cream white green olive teal blue navy purple plum brown grey black
THING = tree pine flowers grass rock house tower bridge fence grave boat ship carriage horse dog cat bird butterfly fish table chair armchair bed desk bookshelf lamp candle fire fireplace window door mirror picture clock piano chest crate barrel book letter key sword crown coin bag cup bottle bowl pot pan knife bread egg apple leaf flask microscope globe telescope. If nothing fits, invent one: {"kind":"any name","tall":height where 100 is a person,"parts":[2 to 6 of {"tone":"a main|b shade|c light|k black|w white|g gold|s steel|r red|n wood","d":"path"}]} drawn in a box 100 high with its base at y=0, top at y=-100, x from -50 to 50, using only M L Q C Z, plus O x y r for a circle and R x y w h r for a rounded box.

Write short, plain, warm sentences. Get every fact right. If you are not sure of a detail, leave it out.
```
