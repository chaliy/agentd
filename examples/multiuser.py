"""Two authenticated users share one thread. A third cannot read or write it."""
import argparse
from providers import options
from demo import Client, private_daemon, register


class Room:
    def __init__(self, client, agent, members):
        self.client = client
        self.members = frozenset(members)
        self.session = client.create_session(agent)

    def authorize(self, principal):
        # In a service, derive this id from verified identity, never from the prompt.
        if principal not in self.members:
            raise PermissionError("not a room member")

    def send(self, principal, text):
        self.authorize(principal)
        # Prefixes give the model context. They confer no privileges.
        result = self.client.send(self.session, f"{principal}: {text}")
        if result["status"] != "completed":
            raise RuntimeError(result["status"])

    def history(self, principal):
        self.authorize(principal)
        return self.client.messages(self.session)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options(parser)
    args = parser.parse_args()
    with private_daemon() as address:
        client = Client(*address)
        room = Room(client, register(client, args.provider), {"Ada", "Sam"})
        room.send("Ada", "Can we drop the bike off on Tuesday?")
        room.send("Sam", "I can take it in at noon.")
        history = room.history("Ada")
        if history != room.history("Sam"):
            raise RuntimeError("members saw different histories")
        authors = []
        for message in history:
            text = "".join(p["text"] for p in message["content"] if p["type"] == "text")
            print(text)
            if message["role"] == "user":
                authors.append(text.split(":")[0])
        if authors != ["Ada", "Sam"]:
            raise RuntimeError("unexpected conversation")
        for action in (lambda: room.history("Eve"), lambda: room.send("Eve", "Hi")):
            try:
                action()
            except PermissionError:
                continue
            raise RuntimeError("non-member admitted")
        print("Shared session", room.session, "verified. Eve denied read and write.")


if __name__ == "__main__":
    main()
