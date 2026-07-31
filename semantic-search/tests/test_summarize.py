from app.summarize import split_sentences


def test_splits_on_sentence_boundaries():
    text = "This is the first sentence. This is the second one! Is this the third?"
    sentences = split_sentences(text)
    assert len(sentences) == 3
    assert sentences[0].startswith("This is the first")


def test_drops_very_short_fragments():
    text = "Ok. This is a proper sentence with enough length to survive filtering."
    sentences = split_sentences(text)
    assert all(len(s) >= 20 for s in sentences)
    assert "Ok." not in sentences


def test_empty_text_returns_no_sentences():
    assert split_sentences("") == []
