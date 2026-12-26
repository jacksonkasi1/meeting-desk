use super::formed;

fn all(cases: &[(&str, &str)]) {
    for (said, written) in cases {
        assert_eq!(formed(said), *written, "said: {said}");
    }
}

fn stay(said: &[&str]) {
    for said in said {
        assert_eq!(formed(said), *said);
    }
}

#[test]
fn tasks_said_one_after_another_become_a_list() {
    all(&[
        (
            "Today task has to be completed. Tomorrow I have to work extra extra project. I have to do some other works too.",
            "1. Today task has to be completed.\n2. Tomorrow I have to work extra project.\n3. I have to do some other works too.",
        ),
        (
            "I need to pay the rent. I must call Asha. I should book the hall. Don't forget to buy milk.",
            "1. I need to pay the rent.\n2. I must call Asha.\n3. I should book the hall.\n4. Don't forget to buy milk.",
        ),
        (
            "I'll buy milk, then I’m going to call Asha, and on Monday I've got to pay the rent.",
            "1. I'll buy milk\n2. I’m going to call Asha\n3. On Monday I've got to pay the rent.",
        ),
        (
            "The report has to be sent. Asha must call the bank. The invoices need to be paid by Friday.",
            "1. The report has to be sent.\n2. Asha must call the bank.\n3. The invoices need to be paid by Friday.",
        ),
        (
            "Tomorrow, I want to finish the deck. We will meet Dr. Rao at 5 p.m. in the office. Remember to print the plan.",
            "1. Tomorrow, I want to finish the deck.\n2. We will meet Dr. Rao at 5 p.m. in the office.\n3. Remember to print the plan.",
        ),
        (
            "I have to pay the rent. And then I need to call Asha. Finally, I must book the hall.",
            "1. I have to pay the rent.\n2. I need to call Asha.\n3. I must book the hall.",
        ),
        (
            "Next week I have to travel to Delhi. On Tuesday, we have to present the plan. By Friday I must submit the form.",
            "1. Next week I have to travel to Delhi.\n2. On Tuesday, we have to present the plan.\n3. By Friday I must submit the form.",
        ),
        (
            "Okay so I have to pay the rent and tomorrow I need to call Asha. i must book the hall.",
            "1. I have to pay the rent\n2. Tomorrow I need to call Asha.\n3. I must book the hall.",
        ),
    ]);
}

#[test]
fn what_stands_around_tasks_stays_text() {
    all(&[
        (
            "It is a busy week. I have to pay the rent. I need to call Asha. I must book the hall. After that it gets calm.",
            "It is a busy week.\n1. I have to pay the rent.\n2. I need to call Asha.\n3. I must book the hall.\n\nAfter that it gets calm.",
        ),
        (
            "These are my plans: I have to pay the rent. I need to call Asha. I must book the hall.",
            "These are my plans:\n1. I have to pay the rent.\n2. I need to call Asha.\n3. I must book the hall.",
        ),
    ]);
}

#[test]
fn tasks_in_tamil_and_hindi() {
    all(&[
        (
            "வாடகை கொடுக்கணும். ஆஷாவை கூப்பிடணும். வேலையை முடிக்க வேண்டும்.",
            "1. வாடகை கொடுக்கணும்.\n2. ஆஷாவை கூப்பிடணும்.\n3. வேலையை முடிக்க வேண்டும்.",
        ),
        (
            "मुझे किराया देना है। कल मुझे आशा को बुलाना है। मुझे रिपोर्ट भेजनी है।",
            "1. मुझे किराया देना है।\n2. कल मुझे आशा को बुलाना है।\n3. मुझे रिपोर्ट भेजनी है।",
        ),
    ]);
    stay(&[
        "எனக்கு பால் வேணும். எனக்கு தண்ணீர் வேணும். எனக்கு காபி வேணும்.",
        "நல்லா இருக்கணும். சந்தோஷமா இருக்கணும். அமைதியா இருக்கணும்.",
        "यह सोना है। यह चाँदी है। यह लोहा है।",
        "मुझे कहना है। मुझे कुछ कहना है। मुझे यही कहना है।",
    ]);
}

#[test]
fn ordinary_talk_stays_prose() {
    stay(&[
        // Two are no list.
        "I have to pay the rent. I need to call Asha.",
        "I have to pay the rent. It was late. I need to call Asha. She was ill. I must book the hall.",
        // Stories.
        "I went home. I had to cook. I wanted to sleep. Then Ravi called me.",
        "I wanted to buy a car. I had to sell my bike. I needed to find money.",
        "He has to leave. She has to stay. They have to talk.",
        // Feelings, talk and opinions.
        "I have to say it was good. I must admit I was wrong. I want to thank Ravi.",
        "I want to be happy. I want to live in peace. I will never forget this day.",
        "We have to talk. We need to change. We must believe in this.",
        "Children should sleep early. Parents must be patient. Everyone has to help.",
        "The state must build houses. The banks must pay for it. The city has to grow.",
        "It has to be good. It must be cheap. It should be small.",
        "Water has to boil. Plants need to grow. Trees must have light.",
        "I always have to cook dinner. I usually have to wash the dishes. I have to work every day.",
        "It will rain today. It will be cold tomorrow. The sun will come back on Friday.",
        "I have to go. I need to sleep. I must rest.",
        "I don't have to pay the rent. I must not call Asha. I will not book the hall.",
        // One thing, told in several sentences.
        "I have to buy a car. I have to pay it in cash. I have to sell it later.",
        // Questions.
        "Do I have to pay the rent? Should I call Asha? Must I book the hall?",
        "I have to pay the rent? I need to call Asha? I must book the hall?",
        // Messages and letters.
        "Hi Ravi, I need to finish the report. I have to call the client. I will send the plan today.",
        "I need to finish the report. I have to call the client. I will send the plan today. Thanks, Asha.",
        "Good morning. I need to finish the report. I have to call the client. I will send the plan today.",
        "I will call you tomorrow. I will send you the file. I will bring your book.",
        "I need to ask you something. I have to show you a picture. I want to visit you.",
        // Tasks in the middle of much else.
        "We met early. Ravi was late. The coffee was cold. It rained. I have to pay the rent. I need to call Asha. I must book the hall. Nobody cared.",
        // Half of it is talk.
        "I have to pay the rent, which is a lot. I need to call Asha. She must know. I must book the hall.",
        "The doctor said I have to eat well. I need to call Asha. He said I must book a room.",
        "If I have to pay the rent, I need to call Asha. But I must book the hall. So I will move.",
        "You will love this place. You will see the sea. You will get good food.",
        "You have to believe. You must be patient. You need to listen.",
        "Asha wants to buy a car. Ravi will sell his bike. Kumar would like to visit Paris.",
        "The team is great. We have to share more. We need to discuss things early. We should go out together.",
        "We should be careful. We should be kind. We should be honest.",
        // Another language.
        "Ich muss gehen. Ich muss Asha anrufen. Ich will schlafen.",
    ]);
}

#[test]
fn things_named_after_they_were_announced_become_a_list() {
    let shopping = "I need three things:\n1. Milk\n2. Bread\n3. Eggs";
    all(&[
        ("I need three things: milk, bread and eggs.", shopping),
        ("I need three things, milk, bread, and eggs.", shopping),
        ("I need three things. Milk, bread and eggs.", "I need three things.\n1. Milk\n2. Bread\n3. Eggs"),
        ("I need three things. Milk. Bread. And eggs.", "I need three things.\n1. Milk\n2. Bread\n3. Eggs"),
        (
            "Hello. We have four important topics: the budget, the new office, hiring and the summer party. We start at nine.",
            "Hello. We have four important topics:\n1. The budget\n2. The new office\n3. Hiring\n4. The summer party\n\nWe start at nine.",
        ),
        (
            "I have three things to do today: pay the rent, call Asha, and book the hall.",
            "I have three things to do today:\n1. Pay the rent\n2. Call Asha\n3. Book the hall",
        ),
        (
            "Please bring the following: a pen, some paper and your badge.",
            "Please bring the following:\n- A pen\n- Some paper\n- Your badge",
        ),
        (
            "There are a few things: milk, bread, and eggs.",
            "There are a few things:\n- Milk\n- Bread\n- Eggs",
        ),
    ]);
}

#[test]
fn what_only_sounds_like_an_enumeration_stays_prose() {
    stay(&[
        "I bought milk, bread and eggs.",
        "I need two things: milk and eggs.",
        "I need three things: milk and bread.",
        "I need three things: milk, bread, eggs and salt.",
        "I need three things: research and development, sales, and marketing.",
        "I bought three things: milk, bread and eggs, and went home.",
        "I bought three things, and then Ravi came, Asha left and we ate.",
        "There are three things. I like tea. I like milk. I went home.",
        "Did you buy three things: milk, bread and eggs?",
        "I like three things about this place and Ravi, Asha and Kumar like it too.",
        "We talked about the following week, Ravi, Asha and me.",
        "It was a few things, really, nothing big, nothing new.",
        "At ten things changed.",
    ]);
}

#[test]
fn words_said_twice_by_mistake_are_left_out() {
    all(&[
        (
            "I will send send the report report to the client.",
            "I will send the report to the client.",
        ),
        (
            "This is an extra extra extra project.",
            "This is an extra project.",
        ),
        ("We need need, you know, time.", "We need, you know, time."),
    ]);
    stay(&[
        "It is very very good, bye bye.",
        "I had had enough of that that day.",
        "What it is, is a plan.",
        "It was a long long way to New York.",
        "The code is five five two and the band is Duran Duran.",
        "I need the file. File it under tax, tax, tax.",
        "Is it no no or so so?",
    ]);
}

#[test]
fn spoken_points_become_a_numbered_list() {
    let said = "Uh, point number one. Today task has to be complete. Then Tomorrow I have to work for uh Exa project. Third, I have to do some other work.";
    assert_eq!(
        formed(said),
        "1. Today task has to be complete.\n2. Tomorrow I have to work for Exa project.\n3. I have to do some other work."
    );
    assert_eq!(
        formed("I have three things, first, buy milk, second, call Asha, and third, pay the rent."),
        "I have three things:\n1. Buy milk\n2. Call Asha\n3. Pay the rent."
    );
    assert_eq!(
        formed("The first thing is the budget. The second thing is the office. Finally, we need a date."),
        "1. The budget.\n2. The office.\n3. We need a date."
    );
    assert_eq!(
        formed("Number one the rent. Number two the salary."),
        "1. The rent.\n2. The salary."
    );
    assert_eq!(
        formed("1. The rent. 2. The salary."),
        "1. The rent.\n2. The salary."
    );
}

/// Speech recognition often hears "point" as another word, and leaves out signs.
#[test]
fn points_that_were_misheard_become_a_list() {
    let wanted = "1. I have to set that meeting today and tomorrow I have to do some other works\n2. I have to do extra work.";
    for said in [
        "The pile number one, I have to set that meeting today and tomorrow I have to do some other works, and pile number two, I have to do extra work.",
        "Point number one I have to set that meeting today and tomorrow I have to do some other works point number two I have to do extra work.",
        "Pint number won, I have to set that meeting today and tomorrow I have to do some other works and point number to, I have to do extra work.",
        "The point number 1, I have to set that meeting today and tomorrow I have to do some other works, and the points number 2, I have to do extra work.",
    ] {
        assert_eq!(formed(said), wanted, "{said}");
    }
    assert_eq!(
        formed("This is for today. Pile number one, call Asha. Pile number two, pay the rent. Pile number three, book the hall."),
        "This is for today.\n1. Call Asha.\n2. Pay the rent.\n3. Book the hall."
    );
    for said in [
        "Pile number one is coal and pile number two is sand.",
        "The pile number one, I have to move it.",
        "Look at point number one, I like it, but discuss point number two, please.",
        "Room number one, I have booked, and room number two, I have not.",
        "Put the paint number one, and the red one.",
    ] {
        assert_eq!(formed(said), said);
    }
}

#[test]
fn points_without_numbers_and_new_lines_are_heard() {
    assert_eq!(
        formed("Bullet point the rent. Bullet point the salary."),
        "- The rent.\n- The salary."
    );
    assert_eq!(
        formed("Hello Ravi. New paragraph. This is the plan. New line. Thank you."),
        "Hello Ravi.\n\nThis is the plan.\nThank you."
    );
    assert_eq!(
        formed("முதலாவது, வாடகை பற்றி பேசணும். இரண்டாவது, சம்பளம் கொடுக்கணும்."),
        "1. வாடகை பற்றி பேசணும்.\n2. சம்பளம் கொடுக்கணும்."
    );
}

#[test]
fn what_only_sounds_like_a_list_stays_a_sentence() {
    for said in [
        "First, I want to thank you.",
        "First week we plan. Second week we build.",
        "The first, second and third rows are empty.",
        "First, we eat. Third, we sleep.",
        "Second, I like it. First, I have to go.",
        "We need a new line of credit for this.",
        "Then I went home. Then I slept.",
        "Um 9 Uhr beginnt der Kurs.",
        "I had had enough of that, very very much.",
        "One day we will see it.",
    ] {
        assert_eq!(formed(said), said);
    }
}

#[test]
fn hesitation_and_words_said_twice_are_left_out() {
    assert_eq!(
        formed("Um, can you send me the the file?"),
        "Can you send me the file?"
    );
    assert_eq!(
        formed("I think, uh, it is is fine, uh."),
        "I think, it is fine,"
    );
    assert_eq!(formed(""), "");
}

#[test]
fn numbers_are_written_in_digits() {
    let same = |said: &str, written: &str| assert_eq!(formed(said), written);
    same("It is twenty five percent.", "It is 25 percent.");
    same("We have two hundred and five people", "We have 205 people");
    same(
        "The rent is five lakh, and more",
        "The rent is 5 lakh, and more",
    );
    same("It is one thousand two hundred.", "It is 1200.");
    same("It was twenty twenty six", "It was twenty twenty six");
    same("We have two or three people", "We have two or three people");
    same("It is fifty fifty", "It is fifty fifty");
    same(
        "You are one hundred and I am ten",
        "You are 100 and I am 10",
    );
}

#[test]
fn what_is_taken_back_is_left_out() {
    all(&[
        ("We meet on Monday, sorry, Tuesday.", "We meet on Tuesday."),
        ("The call is at four, no, five.", "The call is at five."),
        ("The call is at 4 pm, sorry, 5.", "The call is at 5 pm."),
        (
            "The call is at 4 pm, I mean 5 pm, in the office.",
            "The call is at 5 pm, in the office.",
        ),
        (
            "Pay the rent by June. Sorry, July.",
            "Pay the rent by July.",
        ),
        (
            "The bill is twenty five, no wait, thirty five, and it is due.",
            "The bill is 35, and it is due.",
        ),
    ]);
}

#[test]
fn an_answer_or_an_apology_is_no_correction() {
    stay(&[
        "I have to say sorry, Monday is the day.",
        "We can't meet on Monday, sorry, Tuesday.",
        "Is it at 4? No, 5.",
        "The answer is four. No, five.",
        "We are free on Monday, sorry, five people are not.",
        "We need two, sorry, five people came.",
        "I like the plan, no, Tuesday is better.",
        "I worked on Monday, sorry, Tuesday was free.",
        "Choose between Monday, no, Tuesday.",
        "The dates are Monday, Tuesday, and Friday.",
    ]);
}

fn with_symbols(said: &str) -> String {
    super::symbols::written(&formed(said))
}

#[test]
fn emoji_tags_and_commands_are_written_as_signs() {
    for (said, written) in [
        ("See you there pizza emoji.", "See you there 🍕"),
        ("Great work, thumbs up emoji!", "Great work, 👍!"),
        (
            "Good morning folded hands emoji and heart emoji",
            "Good morning 🙏 and ❤️",
        ),
        (
            "Tag Karthik, can you look at this?",
            "@Karthik can you look at this?",
        ),
        ("Hi mention Priya please check.", "Hi @Priya please check."),
        (
            "At the rate Karthik Raja please check.",
            "@Karthik Raja please check.",
        ),
        (
            "Look at this, tag main dot ts and fix it.",
            "Look at this, @main.ts and fix it.",
        ),
        ("Tag file main.ts.", "@main.ts."),
        ("Please run slash deploy now.", "Please run /deploy now."),
        ("Slash clear.", "/clear"),
    ] {
        assert_eq!(with_symbols(said), written, "said: {said}");
    }
}

#[test]
fn ordinary_words_are_no_signs() {
    for said in [
        "I like the pizza emoji.",
        "I like pizza.",
        "I forgot to mention Priya.",
        "Mention Priya in the report.",
        "The price tag is wrong.",
        "The loan is at the rate of 5 percent.",
        "We slash prices today.",
        "Either and slash or.",
        "My emoji is nice.",
        // About emoji.
        "We need new emoji in the app.",
        "I like emoji and I love emoji.",
        "What is the best party emoji?",
        "Heart emoji is my favourite.",
        "I like heart emojis.",
        "Can you add back emoji support?",
        // Something to do, not somebody spoken to.
        "Can you tag Karthik?",
        "Send the report and tag Karthik.",
        "Tag Karthik and Priya in the photo.",
        "Mention Priya and Karthik in the email.",
        "Please mention Friday.",
        "The price tag main.ts is wrong.",
        "At the rate Karthik is going, we will be late.",
        "At the rate Rs 500 it is cheap.",
        "Guten Tag Herr Müller.",
        "Put an at sign Karthik.",
    ] {
        assert_eq!(with_symbols(said), said);
    }
}

#[test]
fn a_model_may_not_lose_signs() {
    use super::symbols::are_kept;
    assert!(are_kept("ok 🍕 @Karthik.", "Okay 🍕, @Karthik."));
    assert!(!are_kept("ok 🍕", "Okay, pizza."));
    assert!(!are_kept("ask @Karthik now", "Ask Karthik now."));
    assert!(are_kept("1 / 2 and me@example.com", "Half."));
}

#[test]
fn signs_in_a_list_do_not_break_it() {
    for (said, written) in [
        (
            "Point one skull emoji. Point two apple emoji.",
            "1. 💀\n2. 🍎",
        ),
        ("1. Skull emoji. 2. Apple emoji.", "1. 💀\n2. 🍎"),
        (
            "Bullet point tag Karthik about it. Bullet point rocket emoji.",
            "- @Karthik about it.\n- 🚀",
        ),
        (
            "Point one run slash deploy. Point two tag main dot ts.",
            "1. Run /deploy.\n2. @main.ts.",
        ),
    ] {
        assert_eq!(with_symbols(said), written, "said: {said}");
    }
}

#[test]
#[rustfmt::skip]
fn everyday_names_of_emoji_are_known() {
    for (name, emoji) in [
        ("skull", "💀"), ("apple", "🍎"), ("car", "🚗"), ("dog", "🐶"), ("cat", "🐱"),
        ("rose", "🌹"), ("book", "📖"), ("phone", "📱"), ("moon", "🌙"), ("rain", "🌧️"),
        ("clock", "🕒"), ("house", "🏠"), ("money", "💰"), ("gift", "🎁"), ("ball", "⚽"),
        ("bike", "🚲"), ("bus", "🚌"), ("train", "🚆"), ("plane", "✈️"), ("pizza", "🍕"),
        ("burger", "🍔"), ("mango", "🥭"), ("fire", "🔥"), ("rocket", "🚀"),
        ("India flag", "🇮🇳"), ("face with tears of joy", "😂"),
    ] {
        assert_eq!(with_symbols(&format!("Look, {name} emoji.")), format!("Look, {emoji}"));
    }
}

#[test]
fn a_misheard_emoji_counts_only_after_a_known_name() {
    for heard in [
        "Moj", "moji", "emoj", "imoji", "emogi", "e-moji", "e moji", "a moji",
    ] {
        assert_eq!(with_symbols(&format!("Good skull {heard}.")), "Good 💀");
        let unknown = format!("Killer {heard}.");
        assert_eq!(with_symbols(&unknown), unknown);
    }
    for said in ["The skull moji.", "Moj.", "He asked for a moji."] {
        assert_eq!(with_symbols(said), said);
    }
}

#[test]
fn commands_are_written_with_a_slash() {
    for (said, written) in [
        ("Slas Sdk chart", "/sdk chart"),
        ("Slash clear.", "/clear"),
        ("Slach clear.", "/clear"),
        ("Slashed review this file.", "/review this file"),
        ("/ Clear.", "/clear"),
        ("/Clear.", "/clear"),
        ("Forward slash clear.", "/clear"),
        ("Slash sdk dash chart", "/sdk-chart"),
        ("Slash code dash review.", "/code-review"),
        ("Slash code hyphen review high.", "/code-review high"),
        ("Please run slas deploy now.", "Please run /deploy now."),
        (
            "Run slash x and then run slash y.",
            "Run /x and then run /y.",
        ),
        (
            "Use slash code dash review, then stop.",
            "Use /code-review, then stop.",
        ),
    ] {
        assert_eq!(with_symbols(said), written, "said: {said}");
    }
    for said in [
        "Slashed prices today.",
        "Slash prices by ten percent.",
        "Slash the budget.",
        "Slash prices today.",
        "Slash marketing costs.",
        "Slash interest rates.",
        "He slashed tires.",
        "I slas deploy.",
        "Slash deploy and go home now.",
        "Use slash or dash.",
        "We use slash commands.",
        "Type slash etc slash hosts.",
        "Slash.",
    ] {
        assert_eq!(with_symbols(said), formed(said), "said: {said}");
    }
}

#[test]
fn what_is_only_signs_is_finished() {
    use super::symbols::is_finished;
    for text in ["/sdk chart", "/clear", "🍕 ❤️!", "@Karthik"] {
        assert!(is_finished(text), "{text}");
    }
    for text in ["Hello", "See you 🍕", "/a b c d e", "1. 💀\n2. Milk"] {
        assert!(!is_finished(text), "{text}");
    }
}

/// What a person really got as a list, with each way to count.
#[test]
fn talk_with_counting_words_is_no_list() {
    let one = "I think it is working well.";
    let two = "even you see, like now I am talking, but it is doesn't taking it like points. No no no, again it is making some mistakes. I am not adding any points, but now it is adding points just because of that word. What is this? I don't understand.";
    for (first, second) in [
        ("First,", "Second,"),
        ("First", "Second"),
        ("Firstly,", "Secondly,"),
        ("1.", "2."),
        ("First of all,", "Second thing,"),
        ("The first thing is", "The second thing is"),
    ] {
        stay(&[&format!("{first} {one} {second} {two}")]);
    }
    stay(&[
        "First I think it is good. Second I don't know, maybe we can see.",
        "The first thing I like is the design. The second thing is the speed.",
        "First I was in Chennai, second I moved to Bangalore.",
        "First, prices increased. Second, sales dropped in May.",
        "First, nobody came. Second, the food was cold.",
        "First, we ate. Second, we slept.",
        "First, call Asha. Second, I think she is right.",
        "First, why are we here? Second, who pays?",
        "1. I like it. 2. It is cheap.",
        "There is one point I want to make, and two points to discuss.",
        "At this point two people left.",
        "At this point, one of them called me.",
        "The second one is better. The first one is cheap.",
        "The first one is cheap. The second one is better.",
        "It was the first time. The second time I was late.",
        "We did it one by one, and then we went home.",
        "On second thought, I would stay. On first sight, it was fine.",
        "Point one is clear. Point two is not.",
        "First come, first served. Second place is open.",
        "I will be there in a second. First I have to eat.",
        "Then we talked. Next, we ate. Finally, we slept.",
        "Next time we can do it. Then it gets better.",
        "Finally, I understand it. That is the point.",
        "The point is that one of the two is wrong.",
        "One or two points are missing. Then it is done.",
        "He came first and she came second. Then they left.",
        "First, thanks for the help. Second, sorry for the noise.",
        "I first met her in May. The second meeting was in June.",
        "In the first week it rained. In the second week it was hot.",
        "My first point is simple, and my second point is not.",
        "First of all, thank you. Then we can begin.",
        "She has two children. First, there is Asha. Second, there is Ravi.",
        "What is the next point? I missed one.",
    ]);
}

#[test]
fn tasks_and_things_that_were_counted_are_a_list() {
    all(&[
        (
            "First, buy milk, second, call Asha.",
            "1. Buy milk\n2. Call Asha.",
        ),
        (
            "First, buy milk. Second, please call Asha about the hall.",
            "1. Buy milk.\n2. Please call Asha about the hall.",
        ),
        (
            "1. Buy milk. 2. The updated plan. 3. I need to call Asha.",
            "1. Buy milk.\n2. The updated plan.\n3. I need to call Asha.",
        ),
        // Asked for in so many words, whatever is in it.
        (
            "Point one I think it is good. Point two I like it.",
            "1. I think it is good.\n2. I like it.",
        ),
    ]);
}

#[test]
fn a_list_ends_where_talk_begins() {
    all(&[
        ("Point one, buy milk. Point two, call Asha. She has the key. I think that is all. We can go.",
         "1. Buy milk.\n2. Call Asha. She has the key.\n\nI think that is all. We can go."),
        ("First, buy milk. Second, call Asha. What do you think?",
         "1. Buy milk.\n2. Call Asha.\n\nWhat do you think?"),
        ("Bullet point the rent. Bullet point the salary. It is a lot.",
         "- The rent.\n- The salary.\n\nIt is a lot."),
    ]);
}

#[test]
fn a_last_then_names_a_point() {
    let list = "1. Today I have some work.\n2. I have a gym.\n3. Dinner.";
    all(&[
        (
            "Point one today I have some work. Point two I have a gym. Then dinner.",
            list,
        ),
        (
            "1. Today I have some work. 2. I have a gym. Then dinner.",
            list,
        ),
        (
            "Point one work. Point two gym. Then dinner. Then go to sleep.",
            "1. Work.\n2. Gym.\n3. Dinner.\n4. Go to sleep.",
        ),
        (
            "Point one write the plan. Point two print it. Then send it to her.",
            "1. Write the plan.\n2. Print it. Then send it to her.",
        ),
        (
            "Point one work. Point two gym. Then we went home early.",
            "1. Work.\n2. Gym. Then we went home early.",
        ),
        (
            "Point one work. Point two gym. Then what?",
            "1. Work.\n2. Gym.\n\nThen what?",
        ),
    ]);
    stay(&["I have a gym. Then dinner."]);
}

#[test]
fn orders_are_counted_without_a_pause() {
    all(&[(
        "First call the bank, second send the report, third book the room.",
        "1. Call the bank\n2. Send the report\n3. Book the room.",
    )]);
    stay(&[
        "First call was good, second call was bad.",
        "First test passed, second test failed.",
        "First order arrived today, second order is late.",
        "The first call the bank made was wrong, second send was fine.",
        "First book I read, second book I liked.",
    ]);
}

#[test]
fn a_last_question_gets_the_sign_that_never_came() {
    all(&[
        (
            "OK, exactly at 12 p.m., can we connect",
            "OK, exactly at 12 p.m., can we connect?",
        ),
        ("So is it ready", "So is it ready?"),
        (
            "I am done. When can we meet",
            "I am done. When can we meet?",
        ),
        ("What is the plan for today", "What is the plan for today?"),
        (
            "If you are free, would you call me",
            "If you are free, would you call me?",
        ),
        ("That is fine, isn’t it", "That is fine, isn’t it?"),
    ]);
    stay(&[
        "Can we connect?",
        "Can we connect.",
        "I asked him can we connect",
        "Can you send the file, I need it today",
        "We can connect at 12",
        "Please do it",
        "Have this ready by noon",
        "Call me, should you need anything",
        "What is done is done",
        "I know what you mean",
        "Is it ready, then send it",
        // Only the first words after a pause say that something is asked.
        "நாளைக்கு can we connect",
    ]);
}

#[test]
fn a_word_said_again_in_another_spelling_takes_its_place() {
    all(&[
        ("Use the AGUI, I mean AG-UI first.", "Use the AG-UI first."),
        (
            "We use the AGUI. Not AGUI, I mean AG-UI.",
            "We use the AGUI. AG-UI.",
        ),
        ("We use AGUI, not AGUI, I mean AG-UI.", "We use AG-UI."),
        (
            "Send it to the Jonathon, sorry, Jonathan.",
            "Send it to the Jonathan.",
        ),
        ("We meet at 5, no, 6.", "We meet at 6."),
        (
            "Ask the Shriram, S H R E E R A M, today.",
            "Ask the Shreeram, today.",
        ),
        (
            "This is the AGUI, I mean A G hyphen U I.",
            "This is the AG-UI.",
        ),
        (
            "This is the Shreeram, spelled S-H-R-E-E-R-A-M.",
            "This is the Shreeram.",
        ),
        (
            "Ask the Aron, A A R O N. I think he is in.",
            "Ask the Aaron. I think he is in.",
        ),
        (
            "Ask the Shriram, S H R E E R A M I think he is in.",
            "Ask the Shreeram I think he is in.",
        ),
    ]);
}

#[test]
fn an_ordinary_no_or_i_mean_takes_nothing_away() {
    stay(&[
        "I like the plan, I mean I really like it.",
        "It is good, I mean great.",
        "I said no, no, no.",
        "I said never, I mean never.",
        "He said the price, no, we did not agree.",
        "This is the Jonathon, sorry, Jonathan is late.",
        "It is not the AGUI, I mean AG-UI.",
        "Not the Jonathon, sorry, Jonathan.",
        "Send it to the Priya, I mean Divya.",
        "We have the plan A B C today.",
        "This is the list, A B C D.",
        "I mean the AG-UI, no doubt.",
        "The cat, I mean the hat, is here.",
    ]);
}

#[test]
fn several_questions_become_points() {
    all(&[
        (
            "I have a few questions. What changes would you like to see on the dashboard? Can I connect my Outlook now? Is the new login complete, or is anything still pending?",
            "I have a few questions.\n- What changes would you like to see on the dashboard?\n- Can I connect my Outlook now?\n- Is the new login complete, or is anything still pending?",
        ),
        (
            "About the dashboard, what changes are being made? What does it look like before and after? Regarding the sign-up reason, how will that affect the flow? Is PostHog integrated? If so, which account is used? Thanks for the help.",
            "- The dashboard: What changes are being made? What does it look like before and after?\n- The sign-up reason: How will that affect the flow?\n- Is PostHog integrated? If so, which account is used?\n\nThanks for the help.",
        ),
    ]);
    stay(&[
        "What changed on the dashboard? Can I connect my Outlook now?",
        "Is PostHog integrated? If so, which account is used? Why?",
        "We met the client. What did he want? Nobody knows. Can we ask the team? I think so. Who will call the bank? Asha will.",
    ]);
}
