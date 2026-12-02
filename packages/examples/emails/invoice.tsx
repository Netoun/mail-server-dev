import {
  Body,
  Column,
  Container,
  Head,
  Heading,
  Hr,
  Html,
  Preview,
  Row,
  Section,
  Text,
} from "@react-email/components";

interface InvoiceLine {
  label: string;
  amount: string;
}

interface InvoiceEmailProps {
  number?: string;
  lines?: InvoiceLine[];
  total?: string;
}

export function InvoiceEmail({
  number = "INV-0042",
  lines = [
    { label: "Pro plan, monthly", amount: "$29.00" },
    { label: "Extra seats (2)", amount: "$10.00" },
  ],
  total = "$39.00",
}: InvoiceEmailProps) {
  return (
    <Html>
      <Head />
      <Preview>Acme invoice {number}</Preview>
      <Body style={body}>
        <Container style={container}>
          <Heading style={heading}>Invoice {number}</Heading>
          <Text style={text}>The invoice is attached as a CSV file.</Text>
          <Section>
            {lines.map((line) => (
              <Row key={line.label}>
                <Column style={text}>{line.label}</Column>
                <Column style={amount}>{line.amount}</Column>
              </Row>
            ))}
          </Section>
          <Hr />
          <Row>
            <Column style={totalStyle}>Total</Column>
            <Column style={{ ...amount, ...totalStyle }}>{total}</Column>
          </Row>
        </Container>
      </Body>
    </Html>
  );
}

InvoiceEmail.PreviewProps = {} satisfies InvoiceEmailProps;

export default InvoiceEmail;

const body = { backgroundColor: "#f4f4f5", fontFamily: "system-ui, sans-serif" };
const container = {
  backgroundColor: "#ffffff",
  margin: "40px auto",
  padding: "32px",
  maxWidth: "480px",
};
const heading = { fontSize: "22px", color: "#18181b" };
const text = { fontSize: "15px", color: "#3f3f46" };
const amount = { ...text, textAlign: "right" as const };
const totalStyle = { fontWeight: 600 };
