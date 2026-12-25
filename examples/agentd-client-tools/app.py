#!/usr/bin/env python3
"""Tools your app runs: agentd keeps the session and calls the model; when the
agent calls one of the app's tools, the turn waits, the app runs the tool
against its own data and hands back the result. Standard library only.

    agentd serve --dev                              # or the Docker setup in README.md
    OPENAI_API_KEY=... python3 app.py

The shop's orders never leave the app: agentd sees only the tool results the
app chooses to give.
"""
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from client import session

# The app's own data, which the tools below read and change.
ORDERS = {
    "A-1042": {"status": "shipped", "carrier": "DHL", "eta": "2026-12-08", "address": "12 Mill Lane"},
    "A-1043": {"status": "packing", "address": "4 Harbour Street"},
}


def lookup_order(order_id):
    order = ORDERS.get(order_id)
    return {"order_id": order_id, **order} if order else {"error": f"no order {order_id}"}


def change_address(order_id, address):
    order = ORDERS.get(order_id)
    if not order:
        return {"error": f"no order {order_id}"}
    if order["status"] == "shipped":
        return {"error": f"{order_id} has shipped; the address can no longer change"}
    order["address"] = address
    return {"order_id": order_id, "address": address, "changed": True}


TOOLS = {"lookup_order": lookup_order, "change_address": change_address}


if __name__ == "__main__":
    with session(HERE / "agents/orders.json") as client:
        used = client.ask("Where is my order A-1042?", TOOLS)
        used += client.ask("Please deliver order A-1043 to 9 Station Road instead.", TOOLS)
        if set(used) != set(TOOLS) or ORDERS["A-1043"]["address"] != "9 Station Road":
            sys.exit("Expected both tools and the new address")
        print("Verified in the in-memory order:", ORDERS["A-1043"]["address"])
